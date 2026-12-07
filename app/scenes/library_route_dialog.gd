class_name LibraryRouteDialog
extends ConfirmationDialog
## A route of the public library (R346) up close: its line, elevation profile and figures, who
## made it and where it starts. Its main button adds the route to the rider's own courses,
## downloading it from Ride with GPS and preparing it like a pasted link, or opens the course
## they made of it before. The route's page and a way to report a problem with it are a click
## away.

## The rider wants `card` (a `OrqwaApp.route_library()` card) in their own courses.
signal add_wanted(card: Dictionary)
## The rider wants their own course of `card`, at `path`.
signal own_wanted(path: String)

# i18n-begin
const SHAPE_LABELS: Dictionary[String, String] = {
	"loop": "Loop",
	"out_and_back": "Out and back",
	"point_to_point": "Point to point",
}
# i18n-end

var _orqwa: OrqwaApp
var _card: Dictionary = {}
var _path_card: PathCard = PathCard.new()
var _profile: ElevationProfile = ElevationProfile.new()
var _byline: Label = Label.new()
var _figures: VBoxContainer = VBoxContainer.new()
var _ridden: Label = Label.new()


func _init() -> void:
	min_size = Vector2i(640, 0)
	add_button(tr("Open on Ride with GPS"), false, "page")
	add_button(tr("Report a problem"), false, "report")
	confirmed.connect(_on_confirmed)
	custom_action.connect(_on_action)
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 14)
	_byline.add_theme_color_override("font_color", UiTheme.MUTED)
	_byline.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_byline.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	rows.add_child(_byline)
	_path_card.custom_minimum_size = Vector2(600, 600 * CourseCard.MAP_ASPECT)
	rows.add_child(_path_card)
	_profile.custom_minimum_size = Vector2(600, 120)
	rows.add_child(_profile)
	rows.add_child(_figures)
	_ridden.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(_ridden)
	add_child(rows)


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa


## Shows `card`, a card of `OrqwaApp.route_library()`.
func open(card: Dictionary) -> void:
	_card = card
	var about: Dictionary = card.get("library", {})
	title = card["name"]
	var parts: PackedStringArray = PackedStringArray()
	var creator: String = about.get("creator", "")
	if not creator.is_empty():
		parts.append(tr("By %s") % creator)
	var place: PackedStringArray = PackedStringArray()
	for key: String in ["place", "region"]:
		var part: String = about.get(key, "")
		if not part.is_empty() and not part in place:
			place.append(part)
	if not place.is_empty():
		parts.append(tr("Starts in %s") % ", ".join(place))
	var shape: String = about.get("shape", "")
	if SHAPE_LABELS.has(shape):
		parts.append(tr(SHAPE_LABELS[shape]))
	_byline.text = " · ".join(parts)
	_byline.visible = not parts.is_empty()
	var track: PackedVector2Array = card.get("track", PackedVector2Array())
	_path_card.imperial = _orqwa.profile().get("units", "metric") == "imperial"
	_path_card.set_track(track)
	var profile: PackedVector2Array = card.get("profile", PackedVector2Array())
	_path_card.set_profile(profile)
	_profile.gradient_colours = _orqwa.profile().get("gradient_colours", false)
	_profile.set_profile(profile)
	_profile.visible = not profile.is_empty()
	for child: Node in _figures.get_children():
		child.queue_free()
	var imperial: bool = _orqwa.profile().get("units", "metric") == "imperial"
	var grid: GridContainer = CourseCard.figure_rows(card, imperial)
	if card.get("estimated_s") != null:
		var seconds: float = card["estimated_s"]
		CourseCard.add_figure(grid, tr("Time estimate"), CourseCard.estimate(seconds))
	_figures.add_child(grid)
	var own: String = about.get("own", "")
	if card.get("last_ridden_unix_s") != null:
		_ridden.text = tr("You have ridden this route.")
	elif not own.is_empty():
		_ridden.text = tr("It is in My routes.")
	else:
		_ridden.text = tr("Velorbit downloads it from Ride with GPS and adds it to My routes.")
	ok_button_text = tr("Open in My routes") if not own.is_empty() else tr("Add to My routes")
	popup_centered()
	get_ok_button().grab_focus()


func _on_confirmed() -> void:
	var about: Dictionary = _card.get("library", {})
	var own: String = about.get("own", "")
	if own.is_empty():
		add_wanted.emit(_card)
	else:
		own_wanted.emit(own)


func _on_action(action: StringName) -> void:
	var about: Dictionary = _card.get("library", {})
	var link: String = about.get("link", "")
	var id: String = about.get("id", "")
	var route_name: String = _card["name"]
	match action:
		&"page":
			OS.shell_open(link)
		&"report":
			OS.shell_open(OrqwaApp.library_report_page(id, route_name))
