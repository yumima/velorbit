class_name PickedFile
extends RefCounted
## A file the rider picked in a file dialog: what the dialogs offer, and which files the core
## is not handed at all.


## What the dialog that adds a course opens, by extension: route files, videos, courses and
## worlds.
static func course_extensions() -> PackedStringArray:
	return (
		OrqwaApp.route_extensions()
		+ PackedStringArray(["oqc", "oqx"])
		+ OrqwaApp.video_extensions()
	)


## The filters of the dialog that adds a course: route files, videos, courses and worlds.
static func course_filters() -> PackedStringArray:
	var videos: PackedStringArray = PackedStringArray()
	for extension: String in OrqwaApp.video_extensions():
		videos.append("*." + extension)
	var routes: PackedStringArray = PackedStringArray()
	for extension: String in OrqwaApp.route_extensions():
		routes.append("*." + extension)
	return PackedStringArray(
		[
			(
				"%s, *.oqc, *.oqx, %s ; %s"
				% [
					", ".join(routes),
					", ".join(videos),
					TranslationServer.translate("Routes, videos, courses and worlds")
				]
			),
			", ".join(routes) + " ; " + TranslationServer.translate("Route files (GPX, TCX, FIT)"),
			(
				"%s ; %s"
				% [
					", ".join(videos),
					TranslationServer.translate(
						"Videos with GPS, route videos (Incyclist .xml, Tacx .rlv)"
					)
				]
			),
			"*.oqc ; " + TranslationServer.translate("ORQWA courses"),
			"*.oqx ; " + TranslationServer.translate("ORQWA worlds"),
		]
	)


## Why ORQWA does not open `picked`, which the rider meant as one of `extensions` (lower case,
## without the dot); "" if it has one of them. Checked by name before the file is
## read, so a file that is something else is never handed to a reader for another format.
static func refusal(picked: String, extensions: PackedStringArray) -> String:
	var file: String = picked.get_file()
	if file.get_extension().to_lower() in extensions:
		return ""
	var dotted: PackedStringArray = PackedStringArray()
	for extension: String in extensions:
		dotted.append("." + extension)
	return (
		TranslationServer.translate("Velorbit cannot open %s: it opens %s files.")
		% [file, ", ".join(dotted)]
	)
