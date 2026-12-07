//! Route files as route planners export them (R1): GPX, TCX courses and FIT courses. Each is
//! recognised by its content, not its name, and turned into GPX, the one form the import and
//! the course library keep. Ride with GPS, Strava, Komoot and Garmin Connect export all three.

use std::fmt::Write as _;
use std::io::Cursor;

use embedded_io_adapters::std::FromStd;
use quick_xml::Reader;
use quick_xml::events::Event;
use rustyfit::Decoder;
use rustyfit::profile::{mesgdef, typedef};

use crate::{RouteError, gpx};

/// The file extensions of route files, for file dialogs and dropped files.
pub const ROUTE_EXTENSIONS: [&str; 3] = ["gpx", "tcx", "fit"];

/// A point of a route file: degrees (WGS84) and, where the file has it, the elevation in
/// metres.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    lat: f64,
    lon: f64,
    elevation: Option<f64>,
}

/// The route in `bytes` (a GPX, TCX or FIT file) as GPX text.
///
/// # Errors
/// [`RouteError::InvalidRouteFile`] for a file that is none of them or holds no positions.
pub fn to_gpx(bytes: &[u8]) -> Result<String, RouteError> {
    // A FIT file says so at bytes 8 to 11 of its header.
    if bytes.get(8..12) == Some(b".FIT") {
        let (name, points) = read_fit(bytes)?;
        return Ok(write_gpx(name.as_deref(), &points));
    }
    let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes));
    if text.contains("<TrainingCenterDatabase") {
        let (name, points) = read_tcx(&text)?;
        return Ok(write_gpx(name.as_deref(), &points));
    }
    if text.contains("<gpx") {
        // Parsed only to refuse a broken or empty file here, as a half-written download is.
        if gpx::parse(&text)
            .map_err(|e| RouteError::InvalidRouteFile(e.to_string()))?
            .points
            .is_empty()
        {
            return Err(RouteError::InvalidRouteFile(
                "the GPX file has no positions".to_owned(),
            ));
        }
        return Ok(text.into_owned());
    }
    Err(RouteError::InvalidRouteFile(
        "not a GPX, TCX or FIT route".to_owned(),
    ))
}

/// The course's name and the positions of its records; records without a position, such as
/// a pause, are left out.
fn read_fit(bytes: &[u8]) -> Result<(Option<String>, Vec<Point>), RouteError> {
    let fit = Decoder::new()
        .decode(FromStd::new(Cursor::new(bytes)))
        .map_err(|_| RouteError::InvalidRouteFile("not a readable FIT file".to_owned()))?
        .ok_or_else(|| RouteError::InvalidRouteFile("empty FIT file".to_owned()))?;
    let name = fit
        .messages
        .iter()
        .filter(|m| m.num == typedef::MesgNum::COURSE)
        .map(|m| mesgdef::Course::from(m).name)
        .find(|n| !n.trim().is_empty());
    let points: Vec<Point> = fit
        .messages
        .iter()
        .filter(|m| m.num == typedef::MesgNum::RECORD)
        .map(mesgdef::Record::from)
        .filter_map(|r| {
            let (lat, lon) = r.position_lat_degrees().zip(r.position_long_degrees())?;
            Some(Point {
                lat,
                lon,
                elevation: r.enhanced_altitude_scaled().or_else(|| r.altitude_scaled()),
            })
        })
        .collect();
    if points.is_empty() {
        return Err(RouteError::InvalidRouteFile(
            "the FIT file has no positions".to_owned(),
        ));
    }
    Ok((name, points))
}

/// The name and track points of a TCX course, or of an activity's laps.
fn read_tcx(xml: &str) -> Result<(Option<String>, Vec<Point>), RouteError> {
    #[derive(PartialEq)]
    enum Capture {
        None,
        Name,
        Lat,
        Lon,
        Elevation,
    }
    let mut reader = Reader::from_str(xml);
    let mut name = None;
    let mut points = Vec::new();
    let mut point: Option<(Option<f64>, Option<f64>, Option<f64>)> = None;
    // The open elements: a course's own name is the `Name` right inside `Course`, not a cue's,
    // a lap's or the `Creator`'s that writes an activity.
    let mut open: Vec<String> = Vec::new();
    let mut capture = Capture::None;
    let mut text = String::new();
    loop {
        let event = reader
            .read_event()
            .map_err(|e| RouteError::InvalidRouteFile(e.to_string()))?;
        match event {
            Event::Start(e) => {
                let element = e.local_name().as_ref().to_owned();
                match element.as_str() {
                    "Trackpoint" => point = Some((None, None, None)),
                    "LatitudeDegrees" if point.is_some() => capture = Capture::Lat,
                    "LongitudeDegrees" if point.is_some() => capture = Capture::Lon,
                    "AltitudeMeters" if point.is_some() => capture = Capture::Elevation,
                    "Name" if open.last().is_some_and(|p| p == "Course") && name.is_none() => {
                        capture = Capture::Name;
                    }
                    _ => {}
                }
                open.push(element);
            }
            Event::Text(t) if capture != Capture::None => text.push_str(&t.xml10_content()),
            Event::CData(t) if capture != Capture::None => text.push_str(&t),
            Event::GeneralRef(r) if capture != Capture::None => {
                if let Some(c) = gpx::resolve_entity(&r) {
                    text.push(c);
                }
            }
            Event::End(e) => {
                let value = text.trim().parse::<f64>().ok();
                match (&capture, point.as_mut()) {
                    (Capture::Lat, Some(p)) => p.0 = value,
                    (Capture::Lon, Some(p)) => p.1 = value,
                    (Capture::Elevation, Some(p)) => p.2 = value,
                    (Capture::Name, _) => {
                        name = Some(text.trim().to_owned()).filter(|n| !n.is_empty());
                    }
                    _ => {}
                }
                capture = Capture::None;
                text.clear();
                if e.local_name().as_ref() == "Trackpoint"
                    && let Some((Some(lat), Some(lon), elevation)) = point.take()
                {
                    points.push(Point {
                        lat,
                        lon,
                        elevation,
                    });
                }
                open.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if points.is_empty() {
        return Err(RouteError::InvalidRouteFile(
            "the TCX file has no positions".to_owned(),
        ));
    }
    Ok((name, points))
}

/// A GPX 1.1 track of `points`, named `name`.
fn write_gpx(name: Option<&str>, points: &[Point]) -> String {
    let mut gpx = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <gpx version=\"1.1\" creator=\"Velorbit\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n<trk>",
    );
    if let Some(name) = name {
        let _ = write!(gpx, "<name>{}</name>", escape(name));
    }
    gpx.push_str("<trkseg>\n");
    for point in points {
        let _ = write!(gpx, "<trkpt lat=\"{}\" lon=\"{}\">", point.lat, point.lon);
        if let Some(elevation) = point.elevation {
            let _ = write!(gpx, "<ele>{elevation}</ele>");
        }
        gpx.push_str("</trkpt>\n");
    }
    gpx.push_str("</trkseg></trk>\n</gpx>\n");
    gpx
}

/// `text` safe inside an XML element.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
// The fixtures' coordinates and heights are small and positive: they fit FIT's integers.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
mod tests {
    use super::*;
    use crate::route_name;
    use rustyfit::Encoder;
    use rustyfit::proto::{FIT, Message};

    /// The points GPX text holds, as the importer reads them.
    fn points_of(gpx_text: &str) -> Vec<(f64, f64, Option<f64>)> {
        gpx::parse(gpx_text)
            .unwrap()
            .points
            .iter()
            .map(|p| (p.lat, p.lon, p.elevation))
            .collect()
    }

    #[test]
    fn gpx_files_are_kept_as_they_are() {
        let file = "\u{FEFF}<gpx><trk><trkseg><trkpt lat=\"1\" lon=\"2\"/></trkseg></trk></gpx>";

        assert_eq!(
            to_gpx(file.as_bytes()).unwrap(),
            file.trim_start_matches('\u{FEFF}')
        );
    }

    #[test]
    fn tcx_courses_become_gpx_with_their_name_and_track_but_not_their_cues() {
        let tcx = r#"<?xml version="1.0"?>
<TrainingCenterDatabase xmlns="http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2">
  <Courses><Course><Name>Col &amp; back</Name>
    <Track>
      <Trackpoint><Time>2026-01-01T00:00:00Z</Time>
        <Position><LatitudeDegrees>45.5</LatitudeDegrees><LongitudeDegrees>6.1</LongitudeDegrees></Position>
        <AltitudeMeters>1200.5</AltitudeMeters><DistanceMeters>0</DistanceMeters></Trackpoint>
      <Trackpoint><DistanceMeters>5</DistanceMeters></Trackpoint>
      <Trackpoint>
        <Position><LatitudeDegrees>45.6</LatitudeDegrees><LongitudeDegrees>6.2</LongitudeDegrees></Position>
      </Trackpoint>
    </Track>
    <CoursePoint><Name>Left</Name>
      <Position><LatitudeDegrees>9</LatitudeDegrees><LongitudeDegrees>9</LongitudeDegrees></Position>
    </CoursePoint>
  </Course></Courses>
</TrainingCenterDatabase>"#;

        let converted = to_gpx(tcx.as_bytes()).unwrap();

        assert_eq!(route_name(&converted).as_deref(), Some("Col & back"));
        assert_eq!(
            points_of(&converted),
            [(45.5, 6.1, Some(1200.5)), (45.6, 6.2, None)],
            "a point without a position is left out, and so is the cue"
        );
    }

    #[test]
    fn fit_courses_become_gpx_with_their_name_and_track() {
        let course = mesgdef::Course {
            name: "Alpe <d'Huez>".to_owned(),
            ..mesgdef::Course::default()
        };
        let record = |lat: f64, lon: f64, altitude: Option<f64>| {
            let mut r = mesgdef::Record::default();
            r.position_lat = semicircles(lat);
            r.position_long = semicircles(lon);
            if let Some(a) = altitude {
                r.enhanced_altitude = ((a + 500.0) * 5.0).round() as u32;
            }
            Message::from(r)
        };
        let mut no_position = mesgdef::Record::default();
        no_position.distance = 500;
        let mut fit = FIT {
            messages: vec![
                Message::from(mesgdef::FileId {
                    r#type: typedef::File::COURSE,
                    ..mesgdef::FileId::default()
                }),
                Message::from(course),
                record(45.05, 6.03, Some(720.0)),
                Message::from(no_position),
                record(45.09, 6.07, None),
            ],
            ..FIT::default()
        };
        let mut buffer = Cursor::new(Vec::new());
        Encoder::new()
            .encode(FromStd::new(&mut buffer), &mut fit)
            .unwrap();
        let bytes = buffer.into_inner();

        let converted = to_gpx(&bytes).unwrap();

        assert_eq!(route_name(&converted).as_deref(), Some("Alpe <d'Huez>"));
        let points = points_of(&converted);
        assert_eq!(points.len(), 2, "the record without a position is left out");
        assert!((points[0].0 - 45.05).abs() < 1e-6 && (points[0].1 - 6.03).abs() < 1e-6);
        assert_eq!(points[0].2, Some(720.0));
        assert_eq!(points[1].2, None);
    }

    #[test]
    fn tcx_activities_are_not_named_after_the_device_that_recorded_them() {
        let tcx = r#"<TrainingCenterDatabase><Activities><Activity Sport="Biking">
  <Id>2026-01-01T00:00:00Z</Id><Lap><Track>
    <Trackpoint><Position><LatitudeDegrees>45.5</LatitudeDegrees>
      <LongitudeDegrees>6.1</LongitudeDegrees></Position></Trackpoint>
  </Track></Lap>
  <Creator><Name>Edge 530</Name></Creator>
</Activity></Activities>
<Author><Name>Connect Api</Name></Author></TrainingCenterDatabase>"#;

        let converted = to_gpx(tcx.as_bytes()).unwrap();

        assert_eq!(
            route_name(&converted),
            None,
            "the file's own name is used instead"
        );
        assert_eq!(points_of(&converted), [(45.5, 6.1, None)]);
    }

    #[test]
    fn a_broken_fit_file_is_refused_in_words() {
        let mut bytes = vec![14, 16, 0, 0, 0, 0, 0, 0];
        bytes.extend_from_slice(b".FIT");

        let error = to_gpx(&bytes).unwrap_err();

        assert_eq!(
            error.to_string(),
            "invalid route file: not a readable FIT file"
        );
    }

    #[test]
    fn other_files_are_refused() {
        assert!(matches!(
            to_gpx(b"PK\x03\x04 a zip"),
            Err(RouteError::InvalidRouteFile(_))
        ));
        assert!(matches!(
            to_gpx(b"<TrainingCenterDatabase></TrainingCenterDatabase>"),
            Err(RouteError::InvalidRouteFile(_))
        ));
        assert!(
            matches!(
                to_gpx(b"<gpx><trk><trkseg>"),
                Err(RouteError::InvalidRouteFile(_))
            ),
            "a GPX download cut short"
        );
    }

    fn semicircles(degrees: f64) -> i32 {
        (degrees * (f64::from(1u32 << 31) / 180.0)).round() as i32
    }
}
