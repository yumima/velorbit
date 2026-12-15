//! What a ride was ridden on, for its upload's description (R364): the trainer's make and model
//! as it tells them, else its advertised name without the serial number many trainers append.

use orqwa_devices::Identity;

/// Company suffixes left out of a manufacturer's name: riders know "Wahoo", not "Wahoo Fitness
/// LLC".
const COMPANY_WORDS: &[&str] = &[
    "fitness", "inc", "inc.", "llc", "ltd", "ltd.", "gmbh", "ag", "sa", "s.a.", "srl", "s.r.l.",
    "spa", "s.p.a.", "b.v.", "bv", "co.", "corp", "corp.", "company", "limited",
];

/// The trainer's name for a ride's description: maker and model where the trainer tells them
/// (`identity`), its `advertised` name otherwise.
#[must_use]
pub fn trainer(advertised: &str, identity: Option<&Identity>) -> String {
    let advertised = without_serial(advertised);
    let maker = identity
        .and_then(|i| i.manufacturer.as_deref())
        .map(company)
        .filter(|m| !m.is_empty());
    let model = identity
        .and_then(|i| i.model.as_deref())
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map_or(advertised, without_serial);
    match maker {
        Some(maker) if !model.to_lowercase().contains(&maker.to_lowercase()) => {
            format!("{maker} {model}")
        }
        _ => model,
    }
}

/// A manufacturer's name without the company form.
fn company(name: &str) -> String {
    let mut words: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .collect();
    while words.len() > 1
        && words
            .last()
            .is_some_and(|w| COMPANY_WORDS.contains(&w.to_lowercase().as_str()))
    {
        words.pop();
    }
    words.join(" ")
}

/// `name` without the trailing serial number trainers append to tell units apart, e.g.
/// "KICKR CORE 5A3B" or "SUITO 12345": a last word of letters and digits with a digit in it.
fn without_serial(name: &str) -> String {
    let name = name.trim();
    match name.rsplit_once(' ') {
        Some((before, last))
            if last.len() >= 3
                && last.chars().any(|c| c.is_ascii_digit())
                && last
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() || c.is_ascii_digit()) =>
        {
            before.trim_end().to_owned()
        }
        _ => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(manufacturer: Option<&str>, model: Option<&str>) -> Identity {
        Identity {
            manufacturer: manufacturer.map(str::to_owned),
            model: model.map(str::to_owned),
            firmware: None,
        }
    }

    #[test]
    fn a_trainer_that_tells_its_maker_and_model_is_named_by_them() {
        let elite = told(Some("Elite"), Some("SUITO-T"));
        assert_eq!(trainer("SUITO", Some(&elite)), "Elite SUITO-T");
        let wahoo = told(Some("Wahoo Fitness"), Some("KICKR CORE"));
        assert_eq!(trainer("KICKR CORE 5A3B", Some(&wahoo)), "Wahoo KICKR CORE");
    }

    #[test]
    fn the_maker_is_not_said_twice_nor_with_its_company_form() {
        let tacx = told(Some("Tacx B.V."), Some("Tacx NEO 2T"));
        assert_eq!(trainer("NEO 2T 12345", Some(&tacx)), "Tacx NEO 2T");
        let saris = told(Some("Saris Cycling Group, Inc."), Some("H3"));
        assert_eq!(trainer("H3", Some(&saris)), "Saris Cycling Group H3");
    }

    #[test]
    fn a_trainer_that_tells_nothing_goes_by_its_name_without_its_serial() {
        assert_eq!(trainer("KICKR CORE 5A3B", None), "KICKR CORE");
        assert_eq!(trainer("SUITO", Some(&told(None, None))), "SUITO");
        assert_eq!(
            trainer("SUITO", Some(&told(Some("Elite"), None))),
            "Elite SUITO"
        );
        // A model number that is part of the name stays.
        assert_eq!(trainer("NEO 2T", None), "NEO 2T");
        assert_eq!(trainer("Direto XR", None), "Direto XR");
    }
}
