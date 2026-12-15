class_name LibraryFinder
extends Node
## The Public library's part of Courses (R346): its actions (check for new routes, suggest
## one), the dialog of a route, and adding a route to My routes, which downloads it from Ride
## with GPS like a pasted link. The Courses tab places [member actions], shows the gallery and
## prepares what comes.

## The route file `path` is here, to add to My routes as the course `route_name` and, with
## `ride`, to open.
signal route_ready(path: String, route_name: String, ride: bool)
## The rider wants their own `course` (a `OrqwaApp.courses()` entry), made of a library route.
signal course_wanted(course: Dictionary)
## A route is being downloaded, named `route_name`; `""` once it is over.
signal fetching(route_name: String)
## Something to tell the rider in the tab's status line, as `news` or as a problem; empty
## clears it.
signal told(message: String, news: bool)
## The library changed, or how far it has come: the gallery is to be shown again.
signal changed
## The rider chose the Public library (`public`) or My routes.
signal collection_chosen(public: bool)

## My routes and the Public library, one chosen at a time, in place of the tab's title.
var switch: HBoxContainer = HBoxContainer.new()

## Where the Courses tab puts the library's actions while it shows.
var actions: HBoxContainer = HBoxContainer.new()
## Whether the Courses tab shows the library, to tell the rider what concerns it.
var showing: bool = false
## Whether the Courses tab can prepare a route now.
var can_take: Callable = func() -> bool: return true
## Gives the map picture of a card, empty for none yet: the Courses tab has them.
var map_wanted: Callable = func(_card: Dictionary) -> PackedByteArray: return PackedByteArray()
var _orqwa: OrqwaApp
var _mine: Button = UiTheme.toggle_chip(tr("My routes"))
var _public: Button = UiTheme.toggle_chip(tr("Public library"))
var _check: Button = Button.new()
var _dialog: LibraryRouteDialog = LibraryRouteDialog.new()
## The route being downloaded, by its request's number (0 for none), and its name.
var _request: int = 0
var _route_name: String = ""
## The rider wants to ride the route being downloaded, not only keep it.
var _ride: bool = false


func _init() -> void:
	switch.add_theme_constant_override("separation", 6)
	# On the toolbar's first line when it wraps.
	switch.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var collections: ButtonGroup = ButtonGroup.new()
	for button: Button in [_mine, _public]:
		button.button_group = collections
		button.add_theme_font_size_override("font_size", 16)
		button.custom_minimum_size.y = 40.0
		button.focus_mode = Control.FOCUS_ALL
		button.pressed.connect(func() -> void: collection_chosen.emit(button == _public))
		switch.add_child(button)
	_mine.tooltip_text = tr("Routes you imported, pasted or made: on this computer only")
	_public.tooltip_text = tr("Routes shared with every Velorbit rider, to find and ride")
	_mine.button_pressed = true
	actions.add_theme_constant_override("separation", 8)
	actions.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_check.tooltip_text = tr("Check for new routes")
	_check.icon = UiIcons.texture("refresh", 18, UiTheme.TEXT)
	_check.custom_minimum_size = Vector2(44, 44)
	_check.pressed.connect(check)
	actions.add_child(_check)
	var suggest: Button = Button.new()
	suggest.text = tr("Suggest a route")
	suggest.tooltip_text = tr(
		"Share a route on Ride with GPS with every rider: a form on GitHub, reviewed before it is listed"
	)
	suggest.custom_minimum_size = Vector2(0, 44)
	suggest.pressed.connect(func() -> void: OS.shell_open(OrqwaApp.library_suggest_page("")))
	actions.add_child(suggest)
	actions.hide()
	_dialog.ride_wanted.connect(_take.bind(true))
	_dialog.add_wanted.connect(_take.bind(false))
	_dialog.own_wanted.connect(_open_own)
	add_child(_dialog)


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_dialog.bind(orqwa)
	_orqwa.route_library_updated.connect(_on_updated)
	_orqwa.route_library_failed.connect(_on_failed)
	_orqwa.route_fetched.connect(_on_fetched)
	_orqwa.remote_routes_failed.connect(_on_fetch_failed)


## Shows the library's actions while `on`, and asks for the library unless it came today.
func show_library(on: bool) -> void:
	showing = on
	(_public if on else _mine).set_pressed_no_signal(true)
	(_mine if on else _public).set_pressed_no_signal(false)
	actions.visible = on
	if on:
		_orqwa.refresh_route_library(false)
	_show_checking()


## Asks for the library now, as the rider does with the check button.
func check() -> void:
	if _orqwa.refresh_route_library(true):
		told.emit("", false)
	_show_checking()
	changed.emit()


## Opens the route of `card`, a card of `OrqwaApp.route_library()`.
func open(card: Dictionary) -> void:
	var png: PackedByteArray = map_wanted.call(card)
	_dialog.open(card, png)


## Shows `png`, the map just drawn for the library's route `id`, where its dialog is open.
func show_map(id: String, png: PackedByteArray) -> void:
	_dialog.show_map(id, png)


## Whether a route is being downloaded.
func is_fetching() -> bool:
	return _request != 0


## What the empty library says: how it is coming along.
func empty_text() -> String:
	if _orqwa.route_library_busy():
		return tr("Getting the public library…")
	if not _orqwa.has_route_library():
		return tr("The public library could not be reached. Check the connection, then try again.")
	return tr("The public library has no routes yet. Suggest one!")


## The check button rests while the library is being asked for.
func _show_checking() -> void:
	_check.disabled = _orqwa.route_library_busy()


func _on_updated(routes: int, new: int) -> void:
	_show_checking()
	if not showing:
		return
	if new > 0:
		told.emit(tr("%d new routes in the public library.") % new, true)
	else:
		told.emit(tr("The public library is up to date: %d routes.") % routes, true)
	changed.emit()


func _on_failed(message: String) -> void:
	_show_checking()
	if showing:
		told.emit(message, false)
		changed.emit()


## Downloads the route of `card` to add it to My routes, as a pasted link would be, and with
## `ride` to open it there; a course made of it before opens at once.
func _take(card: Dictionary, ride: bool) -> void:
	if _request != 0 or not can_take.call():
		told.emit(tr("Wait for the route being downloaded, then try again."), false)
		return
	var about: Dictionary = card.get("library", {})
	var link: String = about.get("link", "")
	var own: String = _orqwa.course_from_route(RwgpsFinder.PLATFORM, link)
	if not own.is_empty():
		_open_own(own)
		return
	var request: int = _orqwa.fetch_route(RwgpsFinder.PLATFORM, link)
	if request == 0:
		told.emit(tr("This route cannot be downloaded."), false)
		return
	_request = request
	_route_name = card["name"]
	_ride = ride
	fetching.emit(_route_name)


func _on_fetched(request: int, path: String) -> void:
	if request != _request:
		return
	_request = 0
	fetching.emit("")
	route_ready.emit(path, _route_name, _ride)


func _on_fetch_failed(request: int, _platform: String, message: String, _again: bool) -> void:
	if request != _request:
		return
	_request = 0
	fetching.emit("")
	told.emit(message, false)


## Opens the rider's course at `path`.
func _open_own(path: String) -> void:
	for course: Dictionary in _orqwa.courses():
		if course.get("path", "") == path:
			course_wanted.emit(course)
			return
