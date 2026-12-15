class_name CoursesTab
extends VBoxContainer
## The course library as a gallery (R39), searched, filtered, sorted and grouped (R67): the
## core picks and orders the courses, this tab shows its choices and the courses it returns.
## Two collections share the screen (R346): My routes, the rider's own, and the Public
## library, routes the Velorbit repository lists for everyone, found the same way; one is
## added to My routes with a click.
## Importing a GPX, a GoPro video with GPS or an Incyclist route video (R17) prepares a new
## course here: it is built, added to the library and opened. A video without GPS cannot become
## a course by itself: a dialog explains how to add it to the course of its GPX route instead.

## Open the detail page of `course` (from `OrqwaApp.courses()`).
signal course_opened(course: Dictionary)
## Open a world summary, with its routes and the shared cover.
signal world_opened(card: Dictionary, cover: PackedByteArray)
## The map `png` of the course or library route `id` was drawn for its card (R408).
signal map_drawn(id: String, png: PackedByteArray)

## Room between the cards, across and down.
const CARD_GAP: int = 20
## How wide the filter panel's rows of chips are before they wrap: seven countries fit.
const CHIPS_WIDTH: float = 600.0
## The toolbar's fields and buttons are this tall, and the title beside them.
const TOOLBAR_HEIGHT: float = 40.0

var _orqwa: OrqwaApp
## Whether the Public library shows rather than the rider's own courses.
var _public_view: bool = false
## The Public library's actions and routes (R346).
var _library: LibraryFinder = LibraryFinder.new()
## My routes and the Public library, one chosen at a time, in place of a title (R346).
var _heading: HBoxContainer = _library.switch
## Search, filters, sort and group, in one row with the title and Import (R85) where the
## window is wide enough.
var _toolbar: HFlowContainer = HFlowContainer.new()
## Between finding and ordering the courses, drawn only while the two share a line.
var _toolbar_rule: VSeparator = VSeparator.new()
var _search: LineEdit = LineEdit.new()
## Opens the filter panel; highlighted while chips are on.
var _filters: Button = Button.new()
var _sort: OptionButton = OptionButton.new()
var _direction: Button = Button.new()
var _group: OptionButton = OptionButton.new()
## The chips by kind, under the Filters button rather than on the page, so that a library
## spanning many countries takes no more rows (R85).
var _filter_panel: PopupPanel = PopupPanel.new()
## A caption and a flow of chips for each kind.
var _chips: GridContainer = GridContainer.new()
var _clear: Button = UiTheme.chip_action(tr("Clear filters"), "cross")
## The chips turned on, under the toolbar while the panel is closed too; a click on one turns
## it off.
var _active: HFlowContainer = HFlowContainer.new()
var _clear_active: Button = UiTheme.chip_action(tr("Clear filters"), "cross")
## What the core offers to choose from (`OrqwaApp.course_library_choices()`); the length bands
## follow the rider's units.
var _choices: Dictionary = {}
## The chips turned on, by kind (`kinds`, `terrains`, `lengths`): the names the core knows.
var _chosen: Dictionary[String, PackedStringArray] = {
	"kinds": PackedStringArray(),
	"terrains": PackedStringArray(),
	"lengths": PackedStringArray(),
	"countries": PackedStringArray(),
	"progress": PackedStringArray(),
}
## The countries the library's courses pass (#230), as the last gallery listed them:
## `[{code, name}]`, `none` for courses whose countries are not known.
var _countries: Array = []
var _descending: bool = false
## The groups shown, each a header and its cards.
var _gallery: VBoxContainer = VBoxContainer.new()
var _empty: Label = Label.new()
var _no_match: VBoxContainer = VBoxContainer.new()
## The map picture of each card seen, by path or library id, null for none: read and decoded
## once rather than on every keystroke.
var _maps: Dictionary[String, Texture2D] = {}
## Draws the maps of the cards in view that have none, or a dark one (R408).
var _card_maps: CardMaps = CardMaps.new()
## The gallery's cards by path or library id, to give each its map once it is drawn; a course
## in several groups, as of the countries it passes, has a card in each.
var _cards: Dictionary[String, Array] = {}
var _import_button: Button = Button.new()
## Routes from Ride with GPS (R324, R335).
var _rwgps: RwgpsFinder = RwgpsFinder.new()
var _loading: ImportProgress = ImportProgress.new()
var _status: Label = Label.new()
var _file_dialog: FileDialog = FileDialog.new()
var _no_gps_dialog: NoGpsDialog = NoGpsDialog.new()
## Every import is named by the rider; a name in use asks before replacing that course (#40).
var _name_dialog: ConfirmationDialog = ConfirmationDialog.new()
var _name_edit: LineEdit = LineEdit.new()
var _replace_dialog: ConfirmationDialog = ConfirmationDialog.new()
## The file waiting for its course name.
var _pending: String = ""
## Whether the course being added opens once it is there: not if the rider added it for later.
var _open_added: bool = true
## What the running import is: "" none, "copy" an Android file being copied in, "gpx" a route
## or "video" a video course being prepared, "oqc" a course file, "probe" a video being looked
## at.
var _importing: String = ""
var _copy: PickedCopy
## The course or world file being imported, removed once the core has copied it (see
## [method PickedFile.forget]).
var _imported_file: String = ""


func _exit_tree() -> void:
	if _copy != null:
		_copy.stop()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_orqwa.loading_progress.connect(_on_loading_progress)
	_orqwa.course_added.connect(_on_course_added)
	_rwgps.bind(_orqwa)
	_rwgps.route_ready.connect(_take_route)
	_rwgps.course_wanted.connect(course_opened.emit)
	_rwgps.told.connect(_tell)
	# A file is given once: only take it while it can be prepared, here and now.
	_rwgps.can_take = func() -> bool: return is_visible_in_tree() and not _is_busy()
	_orqwa.courses_changed.connect(refresh)
	_card_maps.bind(_orqwa)
	_card_maps.drawn.connect(_on_map_drawn)
	_orqwa.route_library_updated.connect(_forget_library_maps.unbind(2))
	_library.map_wanted = _map_of
	_orqwa.failed.connect(_on_failed)
	_library.bind(_orqwa)
	_library.route_ready.connect(_take_route)
	# A second import would end the one under way.
	_library.can_take = func() -> bool: return not _is_busy()
	_library.course_wanted.connect(course_opened.emit)
	_library.told.connect(_tell)
	_library.changed.connect(refresh)
	_library.fetching.connect(_on_library_fetching)
	_library.collection_chosen.connect(show_public)
	_choices = _orqwa.course_library_choices()
	_build_menus()
	_build_chips()
	var view: Dictionary = _orqwa.courses_view()
	var sort: String = view["sort"]
	var group: String = view["group"]
	_select(_sort, sort)
	_select(_group, group)
	_descending = view["descending"]
	_show_direction()
	var public: bool = view.get("public", false)
	show_public(public, false)


## Rebuilds the gallery from the library as the toolbar and chips ask for it.
func refresh() -> void:
	var choices: Dictionary = _orqwa.course_library_choices()
	if choices != _choices:
		# The rider changed units: the length bands have other edges.
		_choices = choices
		_build_chips()
	for child: Node in _gallery.get_children():
		child.queue_free()
	_cards.clear()
	var library: Dictionary = (
		_orqwa.route_library(query()) if _public_view else _orqwa.course_library(query())
	)
	var countries: Array = library["countries"]
	if countries != _countries:
		_countries = countries
		_build_chips()
	var total: int = library["total"]
	var groups: Array = library["groups"]
	for group: Dictionary in groups:
		_add_group(group)
	_empty.text = _empty_text()
	_empty.visible = total == 0
	_toolbar.visible = total > 0
	# With nothing to search, the title takes the row so that Import stays at its end.
	_heading.size_flags_horizontal = (
		Control.SIZE_FILL if _toolbar.visible else Control.SIZE_EXPAND_FILL
	)
	_no_match.visible = total > 0 and groups.is_empty()
	_show_clear(filtered())
	_show_active()
	_show_filters_button()


## Clear filters keeps its place in the panel while there is nothing to clear, so that the
## open panel does not change its size under the mouse.
func _show_clear(active: bool) -> void:
	_clear.modulate.a = 1.0 if active else 0.0
	_clear.disabled = not active
	_clear.mouse_filter = Control.MOUSE_FILTER_STOP if active else Control.MOUSE_FILTER_IGNORE


## What the toolbar and chips ask the library for, as `OrqwaApp.course_library()` takes it.
func query() -> Dictionary:
	return {
		"search": _search.text,
		"sort": _selected(_sort),
		"descending": _descending,
		"group": _selected(_group),
		"kinds": _chosen["kinds"],
		"terrains": _chosen["terrains"],
		"lengths": _chosen["lengths"],
		"countries": _chosen["countries"],
		"in_progress": "in_progress" in _chosen["progress"],
		"unridden": "unridden" in _chosen["progress"],
	}


## Whether a search or a chip hides courses.
func filtered() -> bool:
	if not _search.text.strip_edges().is_empty():
		return true
	for names: PackedStringArray in _chosen.values():
		if not names.is_empty():
			return true
	return false


## Empties the search and turns every chip off; the order and groups stay.
func clear_filters() -> void:
	_search.text = ""
	for kind: String in _chosen:
		_chosen[kind] = PackedStringArray()
	_build_chips()
	refresh()


func _init() -> void:
	add_theme_constant_override("separation", 16)
	# A child from the start, so that it goes with the tab even when the tab is never bound.
	add_child(_rwgps)
	add_child(_library)
	add_child(_card_maps)
	var header: HBoxContainer = HBoxContainer.new()
	header.add_theme_constant_override("separation", 24)
	header.add_child(_heading)
	_build_toolbar()
	header.add_child(_toolbar)
	_import_button.text = tr("Import")
	_import_button.tooltip_text = tr(
		"Route files (GPX, TCX, FIT), videos with GPS, route videos and course files"
	)
	_import_button.icon = UiIcons.texture("download", 18, UiTheme.TEXT)
	_import_button.custom_minimum_size = Vector2(0, 44)
	_import_button.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_import_button.pressed.connect(func() -> void: _file_dialog.popup_centered_ratio(0.7))
	# The two ways to add a course sit together.
	var adding: HBoxContainer = HBoxContainer.new()
	adding.add_theme_constant_override("separation", 8)
	adding.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	adding.add_child(_rwgps.button)
	adding.add_child(_import_button)
	header.add_child(adding)
	header.add_child(_library.actions)
	add_child(header)

	add_child(_rwgps.banner)

	_loading.canceled.connect(_cancel_loading)
	add_child(_loading)
	_status.add_theme_color_override("font_color", Color(1, 0.55, 0.45))
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.hide()
	add_child(_status)

	_build_filter_panel()
	_active.add_theme_constant_override("h_separation", 8)
	_active.add_theme_constant_override("v_separation", 8)
	_clear_active.pressed.connect(clear_filters)
	_active.add_child(_clear_active)
	_active.hide()
	add_child(_active)
	_empty.add_theme_color_override("font_color", UiTheme.MUTED)
	add_child(_empty)
	_build_no_match()
	add_child(_no_match)
	var scroll: ScrollContainer = ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	UiTheme.scroll_down_only(scroll)
	# A card the keyboard or the remote reaches comes into view (#228).
	scroll.follow_focus = true
	_gallery.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_gallery.add_theme_constant_override("separation", 16)
	_gallery.resized.connect(_fit_cards)
	scroll.add_child(_gallery)
	add_child(scroll)

	_file_dialog.title = tr("Open a route file, video, ORQWA course or world")
	_file_dialog.file_mode = FileDialog.FILE_MODE_OPEN_FILE
	_file_dialog.access = FileDialog.ACCESS_FILESYSTEM
	_file_dialog.filters = PickedFile.open_filters(PickedFile.course_filters())
	_file_dialog.use_native_dialog = true
	_file_dialog.file_selected.connect(_on_file_selected)
	add_child(_file_dialog)
	_name_dialog.title = tr("Name the course")
	_name_dialog.ok_button_text = tr("Import")
	_name_edit.custom_minimum_size = Vector2(420, 0)
	_name_edit.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_name_dialog.add_child(_name_edit)
	_name_dialog.register_text_enter(_name_edit)
	_name_dialog.confirmed.connect(_on_name_confirmed)
	_name_dialog.canceled.connect(func() -> void: PickedFile.forget(_pending))  # not imported
	add_child(_name_dialog)
	_replace_dialog.title = tr("Course name in use")
	_replace_dialog.ok_button_text = tr("Replace")
	_replace_dialog.add_button(tr("Keep both"), false, "keep")
	_replace_dialog.confirmed.connect(func() -> void: _import(true))
	_replace_dialog.custom_action.connect(_on_replace_action)
	_replace_dialog.canceled.connect(func() -> void: _name_dialog.popup_centered())
	add_child(_replace_dialog)
	add_child(_no_gps_dialog)


## Search, filters, sort and group above the gallery, which wrap onto a second line in a small
## window (R94).
func _build_toolbar() -> void:
	_toolbar.add_theme_constant_override("h_separation", 12)
	_toolbar.add_theme_constant_override("v_separation", 10)
	_toolbar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_toolbar.sort_children.connect(_on_toolbar_sorted)
	var finding: HBoxContainer = _toolbar_group()
	finding.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var sorting: HBoxContainer = _toolbar_group()
	var grouping: HBoxContainer = _toolbar_group()
	_search.placeholder_text = tr("Search courses")
	_search.clear_button_enabled = true
	_search.right_icon = UiIcons.texture("search", 18, UiTheme.MUTED)
	_search.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_search.custom_minimum_size = Vector2(200, TOOLBAR_HEIGHT)
	_search.text_changed.connect(func(_text: String) -> void: refresh())
	finding.add_child(_search)
	_filters.text = tr("Filters")
	_filters.custom_minimum_size = Vector2(0, TOOLBAR_HEIGHT)
	_filters.icon_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_filters.pressed.connect(_open_filter_panel)
	finding.add_child(_filters)
	sorting.add_child(_toolbar_rule)
	sorting.add_child(_toolbar_label(tr("Sort")))
	_sort.custom_minimum_size = Vector2(150, TOOLBAR_HEIGHT)
	_sort.item_selected.connect(_on_sort_selected)
	sorting.add_child(_sort)
	_direction.custom_minimum_size = Vector2(40, TOOLBAR_HEIGHT)
	_direction.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_direction.pressed.connect(_on_direction_pressed)
	sorting.add_child(_direction)
	grouping.add_child(_toolbar_label(tr("Group")))
	_group.custom_minimum_size = Vector2(120, TOOLBAR_HEIGHT)
	_group.item_selected.connect(func(_index: int) -> void: _view_changed())
	grouping.add_child(_group)


## A part of the toolbar that stays on one line when the toolbar wraps.
func _toolbar_group() -> HBoxContainer:
	var group: HBoxContainer = HBoxContainer.new()
	group.add_theme_constant_override("separation", 12)
	_toolbar.add_child(group)
	return group


## Sort and group starting a line of their own need no rule before them; hidden by colour, as
## leaving out its width could bring them back onto the first line.
func _on_toolbar_sorted() -> void:
	var sorting: Control = _toolbar_rule.get_parent()
	_toolbar_rule.modulate.a = 0.0 if is_zero_approx(sorting.position.x) else 1.0


## The panel of chips: a row for each kind, captioned, and a way to turn them all off.
func _build_filter_panel() -> void:
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	_chips.columns = 2
	_chips.add_theme_constant_override("h_separation", 20)
	_chips.add_theme_constant_override("v_separation", 12)
	rows.add_child(_chips)
	_clear.size_flags_horizontal = Control.SIZE_SHRINK_END
	_clear.pressed.connect(clear_filters)
	rows.add_child(_clear)
	_filter_panel.add_child(rows)
	_filter_panel.popup_hide.connect(_show_filters_button)
	add_child(_filter_panel)


## Opens the filter panel under the Filters button. A click outside closes it, on the button
## too: the panel takes that click.
func _open_filter_panel() -> void:
	var button: Rect2 = Rect2(_filters.get_screen_position(), _filters.size)
	var width: float = _filter_panel.get_contents_minimum_size().x
	# Below the button, from its left edge unless that would run past the window's.
	var left: float = minf(button.position.x, get_viewport_rect().end.x - width)
	_filter_panel.popup(Rect2i(Vector2i(roundi(left), roundi(button.end.y) + 6), Vector2i.ZERO))
	_show_filters_button()


## The Filters button highlighted while chips are on, which are listed under the toolbar rather
## than counted on it; the arrow says whether the panel is open.
func _show_filters_button() -> void:
	var on: bool = false
	for names: PackedStringArray in _chosen.values():
		on = on or not names.is_empty()
	_filters.icon = UiIcons.texture("up" if _filter_panel.visible else "down", 16)
	for state: String in ["normal", "hover"]:
		if on:
			_filters.add_theme_stylebox_override(state, UiTheme.button_chip())
		else:
			_filters.remove_theme_stylebox_override(state)


## The chips turned on, in the order chosen, each with a cross; with Clear filters at the end.
## Hidden while none is on.
func _show_active() -> void:
	for child: Node in _active.get_children():
		if child != _clear_active:
			_active.remove_child(child)
			child.queue_free()
	for kind: String in _chosen:
		for choice: String in _chosen[kind]:
			var chip: Button = UiTheme.toggle_chip(_labels().choice_label(kind, choice))
			if kind == "countries":
				chip.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			chip.set_pressed_no_signal(true)
			chip.icon = UiIcons.texture("cross", 14)
			chip.icon_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			chip.toggled.connect(func(_on: bool) -> void: _remove_filter(kind, choice))
			_active.add_child(chip)
	_active.move_child(_clear_active, -1)
	_active.visible = _toolbar.visible and _active.get_child_count() > 1


## Turns chip `choice` of `kind` off from outside the panel; the panel's chip follows.
func _remove_filter(kind: String, choice: String) -> void:
	var names: PackedStringArray = _chosen[kind]
	if choice in names:
		names.remove_at(names.find(choice))
	_chosen[kind] = names
	_build_chips()
	refresh()


func _toolbar_label(text: String) -> Label:
	var label: Label = Label.new()
	label.text = text
	label.add_theme_color_override("font_color", UiTheme.MUTED)
	return label


## Nothing in the library matches: say so, with a way back to all courses.
func _build_no_match() -> void:
	_no_match.alignment = BoxContainer.ALIGNMENT_CENTER
	_no_match.add_theme_constant_override("separation", 12)
	var title: Label = Label.new()
	title.text = tr("No courses match")
	title.add_theme_font_size_override("font_size", 18)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_no_match.add_child(title)
	var hint: Label = Label.new()
	hint.text = tr("No route matches this search and these filters.")
	hint.add_theme_color_override("font_color", UiTheme.MUTED)
	hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_no_match.add_child(hint)
	var clear: Button = Button.new()
	clear.text = tr("Clear filters")
	clear.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	clear.pressed.connect(clear_filters)
	_no_match.add_child(clear)
	_no_match.hide()


## The sort and group menus, in the core's order; items are named by the core's names.
func _build_menus() -> void:
	for sort: Dictionary in _choices["sorts"]:
		var sort_name: String = sort["name"]
		var sort_label: String = CourseLabels.SORTS.get(sort_name, sort_name)
		_sort.add_item(sort_label)
		_sort.set_item_metadata(_sort.item_count - 1, sort_name)
	for group_name: String in _choices["groups"]:
		var group_label: String = CourseLabels.GROUPS.get(group_name, group_name)
		_group.add_item(group_label)
		_group.set_item_metadata(_group.item_count - 1, group_name)


## A row of chips for each kind: progress, type, terrain, length and country. Country chips
## show once the library spans more than one country.
func _build_chips() -> void:
	for child: Node in _chips.get_children():
		_chips.remove_child(child)
		child.queue_free()
	var kinds: PackedStringArray = _choices["kinds"]
	var terrains: PackedStringArray = _choices["terrains"]
	var lengths: PackedStringArray = PackedStringArray()
	for band: Dictionary in _choices["lengths"]:
		var band_name: String = band["name"]
		lengths.append(band_name)
	var countries: PackedStringArray = PackedStringArray()
	for country: Dictionary in _countries:
		var code: String = country["code"]
		countries.append(code)
	if countries.size() < 2:
		countries.clear()
	# A band or country the rider chose stays chosen only if it is still there.
	_chosen["lengths"] = _kept(_chosen["lengths"], lengths)
	_chosen["countries"] = _kept(_chosen["countries"], countries)
	_add_chips(tr("Progress"), "progress", PackedStringArray(["in_progress", "unridden"]))
	# The library's routes are all ridden in 3D.
	if not _public_view:
		_add_chips(tr("Type"), "kinds", kinds)
	_add_chips(tr("Terrain"), "terrains", terrains)
	_add_chips(tr("Length"), "lengths", lengths)
	if not countries.is_empty():
		_add_chips(tr("Country"), "countries", countries)


## What the choices are called, for this rider's units and courses.
func _labels() -> CourseLabels:
	var labels: CourseLabels = CourseLabels.new()
	labels.bands = _choices["lengths"]
	labels.countries = _countries
	labels.imperial = _orqwa.profile().get("units", "metric") == "imperial"
	return labels


static func _kept(chosen: PackedStringArray, offered: PackedStringArray) -> PackedStringArray:
	var kept: PackedStringArray = PackedStringArray()
	for choice: String in chosen:
		if choice in offered:
			kept.append(choice)
	return kept


func _add_chips(caption: String, kind: String, names: PackedStringArray) -> void:
	var label: Label = _toolbar_label(caption)
	label.add_theme_font_size_override("font_size", 13)
	label.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_chips.add_child(label)
	var flow: HFlowContainer = HFlowContainer.new()
	flow.custom_minimum_size = Vector2(CHIPS_WIDTH, 0)
	flow.add_theme_constant_override("h_separation", 8)
	flow.add_theme_constant_override("v_separation", 8)
	for chip_name: String in names:
		var chip: Button = UiTheme.toggle_chip(_labels().choice_label(kind, chip_name))
		if kind == "countries":
			# Named by the core in the rider's language already.
			chip.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		chip.set_pressed_no_signal(chip_name in _chosen[kind])
		chip.toggled.connect(_on_chip_toggled.bind(kind, chip_name))
		flow.add_child(chip)
	_chips.add_child(flow)
	if flow.get_child_count() > 0:
		# As tall as a chip, so the caption stands level with the first row of them.
		label.custom_minimum_size.y = (flow.get_child(0) as Control).get_combined_minimum_size().y


## A group's header and its cards.
func _add_group(group: Dictionary) -> void:
	var group_name: String = group["group"]
	var courses: Array = group["courses"]
	if not group_name.is_empty():
		var header: HBoxContainer = HBoxContainer.new()
		header.add_theme_constant_override("separation", 10)
		var title: Label = Label.new()
		title.text = _labels().group_label(_selected(_group), group_name)
		var label: String = group.get("label", "")
		if not label.is_empty():
			# A country or collection, named by the core.
			title.text = label
			title.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		title.add_theme_font_size_override("font_size", 18)
		header.add_child(title)
		var count: Label = Label.new()
		count.text = str(courses.size())
		count.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		count.add_theme_color_override("font_color", UiTheme.MUTED)
		count.size_flags_vertical = Control.SIZE_SHRINK_END
		header.add_child(count)
		_gallery.add_child(header)
	var cards: HFlowContainer = HFlowContainer.new()
	cards.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cards.add_theme_constant_override("h_separation", CARD_GAP)
	cards.add_theme_constant_override("v_separation", CARD_GAP)
	var width: float = card_width(_gallery.size.x)
	var imperial: bool = _orqwa.profile().get("units", "metric") == "imperial"
	for course: Dictionary in courses:
		var card: CourseCard = CourseCard.new(course, imperial)
		card.custom_minimum_size.x = width
		var course_path: String = course["path"]
		if not _cards.has(course_path):
			_cards[course_path] = []
		_cards[course_path].append(card)
		if _maps.has(course_path):
			card.set_map_texture(_maps[course_path])
		else:
			card.seen.connect(_show_map.bind(card, course))
		if _public_view:
			card.pressed.connect(_library.open.bind(course))
		else:
			card.pressed.connect(_open_card.bind(course))
		if not course.has("routes"):
			card.seen.connect(_card_maps.want.bind(course))
		cards.add_child(card)
	_gallery.add_child(cards)


## The map picture of `course`, a card of either collection; empty until it has one.
func _map_of(course: Dictionary) -> Texture2D:
	var path: String = course["path"]
	if not _maps.has(path):
		var png: PackedByteArray
		if course.has("library"):
			png = _orqwa.library_picture(path)
		elif course.has("routes"):
			# A world's card shows its cover; each route's own picture is on its page.
			png = _orqwa.world_preview(path)
		else:
			png = _orqwa.course_preview(path)
		_maps[path] = PathCard.map_texture(png)
	return _maps[path]


## A card came into view, the first time its map is needed.
func _show_map(card: CourseCard, course: Dictionary) -> void:
	card.set_map_texture(_map_of(course))


## The library's routes may run elsewhere now; their cards are built again.
func _forget_library_maps() -> void:
	for id: String in _maps.keys():
		if not id.is_absolute_path():
			_maps.erase(id)


## A card's map was drawn: shown at once wherever the course still is.
func _on_map_drawn(id: String, png: PackedByteArray) -> void:
	take_map(id, png)
	map_drawn.emit(id, png)


## Shows `png`, the map now kept of the course or library route `id`, on its cards and in the
## route's dialog.
func take_map(id: String, png: PackedByteArray) -> void:
	var texture: Texture2D = PathCard.map_texture(png)
	_maps[id] = texture
	for card: CourseCard in _cards.get(id, []):
		card.set_map_texture(texture)
	_library.show_map(id, texture)


func _open_card(card: Dictionary) -> void:
	if card.has("routes"):
		var path: String = card["path"]
		world_opened.emit(card, _orqwa.world_preview(path))
	else:
		course_opened.emit(card)


## The unfiltered summary for an imported route, even when the gallery hides its card.
func world_card(path: String) -> Dictionary:
	var library: Dictionary = _orqwa.course_library({})
	for group: Dictionary in library["groups"]:
		for card: Dictionary in group["courses"]:
			for route: Dictionary in card.get("routes", []):
				if route["path"] == path:
					return card
	return {}


## The width of each card in a gallery `available` wide: as many as fit side by side at
## `CourseCard.WIDTH` or wider, sharing the row so it is filled from edge to edge.
static func card_width(available: float) -> float:
	var columns: int = maxi(1, floori((available + CARD_GAP) / (CourseCard.WIDTH + CARD_GAP)))
	# Rounded down so the last card still fits in its row.
	return maxf(CourseCard.WIDTH, floorf((available - CARD_GAP * (columns - 1)) / columns))


func _fit_cards() -> void:
	var width: float = card_width(_gallery.size.x)
	for row: Node in _gallery.get_children():
		if row is HFlowContainer:
			for card: Node in row.get_children():
				(card as Control).custom_minimum_size.x = width


func _on_chip_toggled(on: bool, kind: String, chip_name: String) -> void:
	var names: PackedStringArray = _chosen[kind]
	if on and not chip_name in names:
		names.append(chip_name)
	elif not on and chip_name in names:
		names.remove_at(names.find(chip_name))
	_chosen[kind] = names
	refresh()


## Another order starts in its own direction: the latest courses first, the rest from A,
## short, flat or quick.
func _on_sort_selected(_index: int) -> void:
	for sort: Dictionary in _choices["sorts"]:
		if sort["name"] == _selected(_sort):
			_descending = sort["descending"]
	_show_direction()
	_view_changed()


func _on_direction_pressed() -> void:
	_descending = not _descending
	_show_direction()
	_view_changed()


func _show_direction() -> void:
	_direction.icon = UiIcons.texture("descending" if _descending else "ascending", 20)
	_direction.tooltip_text = tr("Descending") if _descending else tr("Ascending")


func _view_changed() -> void:
	_orqwa.set_courses_view(_selected(_sort), _descending, _selected(_group))
	refresh()


## The core's name of the item chosen in `option`.
static func _selected(option: OptionButton) -> String:
	if option.selected < 0:
		return ""
	var choice: String = option.get_item_metadata(option.selected)
	return choice


static func _select(option: OptionButton, choice: String) -> void:
	for i: int in option.item_count:
		if option.get_item_metadata(i) == choice:
			option.select(i)
			return


func _ready() -> void:
	get_window().files_dropped.connect(_on_files_dropped)


## A file dragged onto the window, e.g. a route straight from the browser's downloads, is
## taken as if picked with Import, while the course library shows and nothing else is being
## imported or named.
func _on_files_dropped(files: PackedStringArray) -> void:
	if not is_visible_in_tree() or files.is_empty() or _is_busy():
		return
	_on_file_selected(files[0])


## Prepares the route file `path` as a course named `route_name`, as the name dialog would
## suggest; only a name in use asks. `open` shows the course once it is there.
func _take_route(path: String, route_name: String, open: bool = true) -> void:
	_pending = path
	_open_added = open
	_name_edit.text = route_name
	_on_name_confirmed()


## Shows `message` in the status line, as `news` or as a problem; empty hides it.
func _tell(message: String, news: bool = false) -> void:
	_status.text = message
	_status.visible = not message.is_empty()
	_status.add_theme_color_override("font_color", UiTheme.MUTED if news else UiTheme.DANGER_TEXT)


## Whether a file is being imported, copied or named, so another must wait.
func _is_busy() -> bool:
	return (
		not _importing.is_empty()
		or _copy != null
		or _name_dialog.visible
		or _replace_dialog.visible
		or _no_gps_dialog.visible
		or _rwgps.picking()
		or _library.is_fetching()
	)


func _on_file_selected(picked: String) -> void:
	var refusal: String = PickedFile.refusal(picked, PickedFile.course_extensions())
	if not refusal.is_empty():
		_status.text = refusal
		_status.show()
		return
	_status.hide()
	if not picked.begins_with("content://"):
		_open_picked(picked)
		return
	_start_loading("copy", tr("Copying %s …") % PickedFile.name_of(picked).get_file())
	_copy = PickedCopy.new()
	_copy.progressed.connect(_on_copy_progressed.bind(_copy))
	_copy.finished.connect(_on_copied.bind(_copy, picked))
	_copy.start(picked)


# Each copy's signals carry it: one cancelled reports after the next has started.
func _on_copy_progressed(done: int, total: int, copy: PickedCopy) -> void:
	if copy == _copy:
		_loading.set_share(float(done) / float(maxi(total, 1)))


func _on_copied(path: String, copy: PickedCopy, picked: String) -> void:
	if copy != _copy:
		return
	_copy = null
	_stop_loading()
	# Not copied: the core reports the address itself as unreadable.
	_open_picked(path if not path.is_empty() else picked)


## Opens a picked file the core can read: a world or course file is imported, anything else
## named first.
func _open_picked(path: String) -> void:
	_open_added = true
	var extension: String = path.get_extension().to_lower()
	if extension == "oqx":
		# A world's routes keep their author's names (R282): nothing to name. Checking a large
		# world takes a while and cannot be stopped halfway.
		_start_loading("oqx", tr("Checking %s …") % path.get_file(), false)
		_imported_file = path
		_orqwa.import_course(path)
		return
	if not extension in OrqwaApp.route_extensions() and not extension in ["oqc", "xml", "rlv"]:
		# Set so that a video that cannot be read is reported like a failed import.
		_importing = "probe"
		var probe: Dictionary = _orqwa.video_probe(path)
		if probe.is_empty() or not probe["has_gps"]:
			# One without GPS is added from its GPX course's page, picked there again.
			PickedFile.forget(path)
			if not probe.is_empty():
				_importing = ""
				_no_gps_dialog.explain(path.get_file())
			return
		_importing = ""
	_pending = path
	_name_edit.text = OrqwaApp.suggested_course_name(path)
	_name_dialog.popup_centered()
	_name_edit.grab_focus()
	_name_edit.select_all()


func _on_name_confirmed() -> void:
	var name: String = _name_edit.text.strip_edges()
	if name.is_empty():
		_name_dialog.popup_centered.call_deferred()
		return
	if _orqwa.course_exists(name):
		_replace_dialog.dialog_text = (
			tr("A course named “%s” exists already. Replace it, or keep both?") % name
		)
		_replace_dialog.popup_centered()
	else:
		_import(false)


func _on_replace_action(action: StringName) -> void:
	_replace_dialog.hide()
	if action == &"keep":
		_import(false)


## Imports the pending file as the course named in the name dialog.
func _import(replace: bool) -> void:
	_orqwa.name_next_import(_name_edit.text.strip_edges(), replace)
	var path: String = _pending
	var extension: String = path.get_extension().to_lower()
	match extension:
		"oqc":
			_importing = "oqc"
			_imported_file = path
			_orqwa.import_course(path)
		_ when extension in OrqwaApp.route_extensions():
			_start_loading("gpx", tr("Loading %s …") % path.get_file())
			_imported_file = path
			_orqwa.add_route(path, false)
		_:
			_start_loading("video", tr("Loading %s …") % path.get_file())
			_imported_file = path  # the course gets its own copy of the video (#165)
			_orqwa.load_video(path, false)


## Shows `text` while a `kind` of import runs; one that cannot be stopped is not `cancelable`
## and its bar only moves.
func _start_loading(kind: String, text: String, cancelable: bool = true) -> void:
	_importing = kind
	_import_button.disabled = true
	_rwgps.button.disabled = true
	_loading.start(text, cancelable, cancelable)


func _on_loading_progress(step: String, unit: String, done: int, total: int) -> void:
	if _importing == "gpx" or _importing == "video":
		_loading.step(step, unit, done, total)


func _cancel_loading() -> void:
	if _importing == "copy" and _copy != null:
		_copy.cancel()
		_copy = null
		_stop_loading()
		return
	if _importing != "gpx" and _importing != "video":
		return
	_orqwa.cancel_loading()
	_stop_loading()


## Ends the import, done or not: a picked file's copy goes (the core has its own if done).
func _stop_loading() -> void:
	_forget_imported_file()
	_importing = ""
	_loading.hide()
	_import_button.disabled = false
	_rwgps.button.disabled = false


## A prepared route (or an imported course file) is in the library: show it and open it.
func _on_course_added(path: String) -> void:
	# Before the wait below: another import may begin meanwhile.
	var importing: String = _importing
	var open: bool = _open_added
	_stop_loading()
	# The course's map picture for its card (#192), from the map loaded with it (#203).
	if _orqwa.course_preview_outdated(path):
		var png: PackedByteArray = await MapPreview.capture(
			get_tree(), _orqwa.course_map(path), _orqwa.track(2000)
		)
		if not png.is_empty():
			_orqwa.set_course_preview(path, png)
	# A course replaced under the same name has another picture.
	if importing == "oqx":
		_maps.clear()
	else:
		_maps.erase(path)
	refresh()
	if importing.is_empty():
		return
	if importing == "oqx":
		var card: Dictionary = world_card(path)
		if not card.is_empty():
			_open_card(card)
		return
	for course: Dictionary in _orqwa.courses():
		if course["path"] == path and open:
			course_opened.emit(course)
		elif course["path"] == path:
			_tell(tr("%s is in My routes, ready to ride.") % course["name"], true)


func _on_failed(message: String) -> void:
	if _importing.is_empty():
		return
	_stop_loading()
	_tell(message)


func _forget_imported_file() -> void:
	PickedFile.forget(_imported_file)
	_imported_file = ""


## Shows the Public library (R346) or the rider's own courses, remembered when `remember`;
## the library is asked for when it has not been today.
func show_public(public: bool, remember: bool = true) -> void:
	_public_view = public
	_rwgps.button.visible = not public
	_import_button.visible = not public
	_search.placeholder_text = (
		tr("Search by name, place or creator") if public else tr("Search courses")
	)
	if remember:
		_orqwa.set_courses_public(public)
		_tell("")
	_library.show_library(public)
	_build_chips()
	refresh()


## What the empty gallery says: how to add a course, or how the library is coming along.
func _empty_text() -> String:
	if _public_view:
		return _library.empty_text()
	return tr("No courses yet. Paste a Ride with GPS link or import a route file or video.")


## A library route is downloaded (`route_name`), or no longer (`""`).
func _on_library_fetching(route_name: String) -> void:
	if route_name.is_empty():
		_stop_loading()
		return
	_start_loading("fetch", tr("Downloading %s from Ride with GPS…") % route_name, false)
