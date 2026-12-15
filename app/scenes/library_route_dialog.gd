class_name LibraryRouteDialog
extends ConfirmationDialog
## A route of the public library (R346) up close: its line, elevation profile and figures, who
## made it and where it starts. Its main button rides the route (R370): that downloads it from
## Ride with GPS into the rider's own courses, like a pasted link, and opens it there, or opens
## the course they made of it before. Another adds it without leaving the library. The route's
## page and a way to report a problem with it are a click away.

## The rider wants to ride `card` (a `OrqwaApp.route_library()` card), not among their courses.
signal ride_wanted(card: Dictionary)
## The rider wants `card` in their own courses, for later.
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
var _add: Button


func _init() -> void:
	min_size = Vector2i(640, 0)
	ok_button_text = tr("Ride this route")
	_add = add_button(tr("Add to My routes"), false, "add")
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


## Shows `card`, a card of `OrqwaApp.route_library()`, on its map `png` (R408), empty for none.
func open(card: Dictionary, png: PackedByteArray = PackedByteArray()) -> void:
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
	_path_card.set_map(png)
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
		_ridden.text = tr("To ride it, Velorbit downloads it from Ride with GPS into My routes.")
	_add.visible = own.is_empty()
	popup_centered()
	get_ok_button().grab_focus()


## Puts the map `png` under the route if it is `id`'s, as it was drawn while the dialog is open.
func show_map(id: String, png: PackedByteArray) -> void:
	if visible and _card.get("path", "") == id:
		_path_card.set_map(png)


func _on_confirmed() -> void:
	var about: Dictionary = _card.get("library", {})
	var own: String = about.get("own", "")
	if own.is_empty():
		ride_wanted.emit(_card)
	else:
		own_wanted.emit(own)


func _on_action(action: StringName) -> void:
	var about: Dictionary = _card.get("library", {})
	var link: String = about.get("link", "")
	var id: String = about.get("id", "")
	var route_name: String = _card["name"]
	match action:
		&"add":
			hide()
			add_wanted.emit(_card)
		&"page":
			OS.shell_open(link)
		&"report":
			OS.shell_open(OrqwaApp.library_report_page(id, route_name))
