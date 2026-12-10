class_name CourseLabels
extends RefCounted
## What the Courses tab calls the choices of its gallery, by the names the core knows them by.
## Single words are left untranslated: the control that shows one translates it.

# i18n-begin
const SORTS: Dictionary[String, String] = {
	"name": "Name",
	"length": "Length",
	"climbing": "Climbing",
	"time": "Estimated time",
	"added": "Date added",
	"ridden": "Last ridden",
}
const GROUPS: Dictionary[String, String] = {
	"none": "None",
	"type": "Type",
	"terrain": "Terrain",
	"length": "Length",
	"country": "Country",
	"collection": "Collection",
}
const KINDS: Dictionary[String, String] = {"3d": "3D", "video": "Video", "world": "World"}
const TERRAINS: Dictionary[String, String] = {
	"flat": "Flat",
	"rolling": "Rolling",
	"hilly": "Hilly",
	"mountainous": "Mountainous",
}
# i18n-end
## The kind of chip the groups are of, by how they are grouped.
const GROUP_KINDS: Dictionary[String, String] = {
	"type": "kinds",
	"terrain": "terrains",
	"country": "countries",
	"collection": "collections",
}
const METERS_PER_MILE: float = 1609.344

## The length bands the core offers (`OrqwaApp.course_library_choices()["lengths"]`).
var bands: Array = []
## The countries the library's courses pass: `[{code, name}]`.
var countries: Array = []
var imperial: bool = false


## The label of chip or group `choice` of `kind` (`kinds`, `terrains`, `lengths`, `countries`,
## `collections` or `progress`).
func choice_label(kind: String, choice: String) -> String:
	match kind:
		"progress":
			return tr("Not ridden yet") if choice == "unridden" else tr("In progress")
		"kinds":
			return KINDS.get(choice, choice)
		"terrains":
			return TERRAINS.get(choice, choice)
		"countries":
			return _country(choice)
		"collections":
			# The others carry their name with them.
			return tr("Not in a collection")
	return _length(choice)


## The label of a group named `choice`, the courses being grouped by `group`.
func group_label(group: String, choice: String) -> String:
	var kind: String = GROUP_KINDS.get(group, "lengths")
	return choice_label(kind, choice)


## A country's name as the core gave it, or "No country" for the courses whose countries are
## not known.
func _country(code: String) -> String:
	if code == "none":
		return tr("No country")
	for country: Dictionary in countries:
		if country["code"] == code:
			var country_name: String = country["name"]
			return country_name
	return code


## A length band in the rider's units, e.g. "< 25 km", "25–50 km" or "≥ 100 km".
func _length(band_name: String) -> String:
	var unit: String = "mi" if imperial else "km"
	var per_unit: float = METERS_PER_MILE if imperial else 1000.0
	for band: Dictionary in bands:
		if band["name"] != band_name:
			continue
		var from_m: float = band["from_m"]
		var to_m: float = band["to_m"]
		var from: int = roundi(from_m / per_unit)
		var to: int = roundi(to_m / per_unit)
		if from == 0:
			return "< %d %s" % [to, unit]
		if to == 0:
			return "≥ %d %s" % [from, unit]
		return "%d–%d %s" % [from, to, unit]
	return band_name
