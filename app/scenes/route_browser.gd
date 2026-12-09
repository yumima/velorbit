class_name RouteBrowser
extends ConfirmationDialog
# gdlint: disable=max-line-length
## The rider's routes at a connected app such as Ride with GPS (R335): their own, searched by
## name, or a collection's; or the route a pasted link points to. The route picked is fetched
## and handed on to be prepared as a course, like a route file. Without an account it only
## takes a pasted link, to a route the platform shows to anyone (R341).

## The route picked is on this computer as the GPX file `path`, to import as `name`.
signal route_chosen(path: String, name: String)
## The route picked was prepared as the course in `path` before: that course is wanted.
signal course_wanted(path: String)
## The rider wants to look for a route on the platform's site instead.
signal find_on_site

## Typing settles for this long before the search goes out.
const SEARCH_DELAY_S: float = 0.4
const METERS_PER_MILE: float = 1609.344
const FEET_PER_METER: float = 3.28084
const MIN_SIZE: Vector2i = Vector2i(640, 440)

var _orqwa: OrqwaApp
var _platform: String = ""
var _platform_name: String = ""
var _imperial: bool = false
## The request whose answer is awaited; answers to any other are stale.
var _request: int = 0
## The request for the rider's collections, answered apart from the routes.
var _collections_request: int = 0
## The next page of the rider's own routes, while one follows.
var _next_page: int = 1
var _fetching: bool = false
## Taking only a pasted link: no account is connected.
var _link_only: bool = false
## The name of the route being fetched; empty for one a link points to.
var _route_name: String = ""
## The collections, by their place in the source menu after "Your routes".
var _collections: Array[String] = []
var _search: LineEdit = LineEdit.new()
var _source: OptionButton = OptionButton.new()
var _list: Tree = Tree.new()
var _more: Button = Button.new()
var _status: Label = Label.new()
var _site: LinkButton = LinkButton.new()
var _hint: Label = Label.new()
## The search text's length before its last change, to tell a paste from typing.
var _typed: int = 0
var _search_timer: Timer = Timer.new()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_orqwa.remote_routes.connect(_on_routes)
	_orqwa.route_fetched.connect(_on_fetched)
	_orqwa.remote_routes_failed.connect(_on_failed)


## Opens the rider's routes on `platform`, named `platform_name`.
func open(platform: String, platform_name: String) -> void:
	_start(platform, platform_name, false)
	min_size = MIN_SIZE
	title = tr("Your routes on %s") % platform_name
	_site.text = tr("Find a route on %s instead") % platform_name
	_search.placeholder_text = tr("Search by name, or paste a route's link")
	_source.add_item(tr("Your routes"))
	popup_centered(Vector2i(760, 560))
	_search.grab_focus()
	_list_mine(true)
	_collections_request = _orqwa.list_route_collections(_platform)


## Takes a link to a route on `platform`, named `platform_name`, with no account connected.
func open_link(platform: String, platform_name: String) -> void:
	_start(platform, platform_name, true)
	title = tr("Ride a route from %s") % platform_name
	_site.text = tr("Find a route on %s") % platform_name
	_search.placeholder_text = tr("Paste a route's link, such as https://ridewithgps.com/routes/…")
	_hint.text = (
		tr(
			"Open a route on %s, copy its link from your browser's address bar and paste it here. No account needed for routes shared publicly; connect %s under Profile, Connected apps to see your own routes."
		)
		% [platform_name, platform_name]
	)
	min_size = Vector2i(560, 0)
	popup_centered(Vector2i(640, 0))
	reset_size()
	_search.grab_focus()


## Whether the dialog only takes a pasted link.
func is_link_only() -> bool:
	return _link_only


## Whether the dialog is open for a link and has not begun fetching one.
func is_waiting_for_link() -> bool:
	return visible and _link_only and not _fetching


func _start(platform: String, platform_name: String, link_only: bool) -> void:
	_platform = platform
	_platform_name = platform_name
	_link_only = link_only
	_imperial = _orqwa.profile().get("units", "metric") == "imperial"
	_search.text = ""
	_typed = 0
	_fetching = false
	_source.clear()
	_collections.clear()
	_show_routes([], false, true)
	_status.hide()
	_source.visible = not link_only
	_list.visible = not link_only
	_hint.visible = link_only
	_more.visible = false


func _init() -> void:
	ok_button_text = tr("Ride this route")
	# Stays open while the route is fetched, to say what went wrong otherwise.
	dialog_hide_on_ok = false
	min_size = MIN_SIZE
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 8)
	var top: HBoxContainer = HBoxContainer.new()
	top.add_theme_constant_override("separation", 8)
	_search.clear_button_enabled = true
	_search.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_search.custom_minimum_size = Vector2(0, 40)
	_search.text_changed.connect(_on_search_changed)
	_search.text_submitted.connect(func(_text: String) -> void: _search_now())
	top.add_child(_search)
	_source.custom_minimum_size = Vector2(200, 40)
	_source.item_selected.connect(_on_source_selected)
	top.add_child(_source)
	rows.add_child(top)
	_hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_hint.custom_minimum_size = Vector2(560, 0)
	_hint.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(_hint)
	_list.columns = 4
	_list.hide_root = true
	_list.select_mode = Tree.SELECT_ROW
	_list.column_titles_visible = true
	_list.set_column_title(0, tr("Route"))
	_list.set_column_title(1, tr("Where"))
	_list.set_column_title(2, tr("Distance"))
	_list.set_column_title(3, tr("Climb"))
	_list.set_column_expand(0, true)
	_list.set_column_expand_ratio(0, 3)
	_list.set_column_expand(1, true)
	_list.set_column_expand_ratio(1, 2)
	for column: int in [2, 3]:
		_list.set_column_expand(column, false)
		_list.set_column_custom_minimum_width(column, 100)
	# Route names and places are the rider's own words.
	_list.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_list.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_list.item_selected.connect(_show_ok)
	_list.item_activated.connect(_on_confirmed)
	rows.add_child(_list)
	_more.text = tr("Show more")
	_more.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	_more.pressed.connect(func() -> void: _list_mine(false))
	rows.add_child(_more)
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.custom_minimum_size = Vector2(600, 0)
	# Failures come translated from OrqwaApp, with the platform's own words.
	_status.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	rows.add_child(_status)
	_site.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_site.pressed.connect(_on_site_pressed)
	rows.add_child(_site)
	add_child(rows)
	_search_timer.one_shot = true
	_search_timer.wait_time = SEARCH_DELAY_S
	_search_timer.timeout.connect(_search_now)
	add_child(_search_timer)
	confirmed.connect(_on_confirmed)


func _ready() -> void:
	theme = UiTheme.build()


func _on_search_changed(_text: String) -> void:
	var pasted: bool = _search.text.length() - _typed > 1
	_typed = _search.text.length()
	_show_ok()
	if _is_link():
		_search_timer.stop()
		_say(tr("Choose Ride this route to fetch the route this link points to."), UiTheme.MUTED)
		return
	if _link_only:
		# Quiet while typing, judged on Enter; a paste comes whole, so it is judged at once.
		if pasted and not _search.text.strip_edges().is_empty():
			_say_not_a_route()
		else:
			_status.hide()
		return
	_search_timer.start()


func _search_now() -> void:
	_search_timer.stop()
	if _is_link():
		_on_confirmed()
		return
	if _link_only:
		if not _search.text.strip_edges().is_empty():
			_say_not_a_route()
		return
	if _source.selected != 0:
		_source.select(0)
	_list_mine(true)


func _on_source_selected(index: int) -> void:
	if index == 0:
		_list_mine(true)
		return
	_request = _orqwa.list_collection_routes(_platform, _collections[index - 1])
	_show_routes([], false, true)
	_say(tr("Loading…"), UiTheme.MUTED)


## The rider's own routes matching the search: from the first page with `fresh`, else the
## next.
func _list_mine(fresh: bool) -> void:
	if fresh:
		_next_page = 1
		_show_routes([], false, true)
	_request = _orqwa.list_routes(_platform, _next_page, _search.text.strip_edges())
	_more.disabled = true
	_say(tr("Loading…"), UiTheme.MUTED)


func _on_routes(
	request: int, platform: String, routes: Array, collections: Array, more: bool
) -> void:
	if platform != _platform or not visible:
		return
	if request == _collections_request:
		_collections.clear()
		for collection: Dictionary in collections:
			var id: String = collection.get("id", "")
			var collection_name: String = collection.get("name", "")
			_collections.append(id)
			_source.add_item(collection_name)
			_source.set_item_tooltip(_source.item_count - 1, collection_name)
		return
	if request != _request:
		return
	_show_routes(routes, more, _next_page == 1)
	_next_page += 1
	if _list.get_root().get_child_count() > 0:
		_status.hide()
	elif _search.text.strip_edges().is_empty():
		_say(tr("No routes here yet."), UiTheme.MUTED)
	else:
		_say(tr("No routes match “%s”.") % _search.text.strip_edges(), UiTheme.MUTED)


## Lists `routes` after those shown already, or instead of them with `fresh`.
func _show_routes(routes: Array, more: bool, fresh: bool) -> void:
	if fresh:
		_list.clear()
		_list.create_item()
	for route: Dictionary in routes:
		var item: TreeItem = _list.create_item()
		var route_name: String = route.get("name", "")
		var place: String = route.get("place", "")
		var distance: float = route.get("distance_m", 0.0)
		var climb: float = route.get("elevation_gain_m", 0.0)
		item.set_text(0, route_name)
		item.set_tooltip_text(0, route_name)
		item.set_text(1, place)
		item.set_text(2, _distance(distance))
		item.set_text_alignment(2, HORIZONTAL_ALIGNMENT_RIGHT)
		item.set_text(3, _climb(climb))
		item.set_text_alignment(3, HORIZONTAL_ALIGNMENT_RIGHT)
		var url: String = route.get("url", "")
		item.set_metadata(0, url)
	_more.visible = more and not _link_only
	_more.disabled = false
	_show_ok()


func _distance(meters: float) -> String:
	if _imperial:
		return "%.1f mi" % (meters / METERS_PER_MILE)
	return "%.1f km" % (meters / 1000.0)


func _climb(meters: float) -> String:
	if _imperial:
		return "%d ft" % roundi(meters * FEET_PER_METER)
	return "%d m" % roundi(meters)


## The route is fetched: the one the pasted link points to, else the one picked.
func _on_confirmed() -> void:
	if _fetching:
		return
	var link: String = ""
	var route_name: String = ""
	if _is_link():
		link = _search.text.strip_edges()
	else:
		var item: TreeItem = _list.get_selected()
		if item == null:
			return
		link = item.get_metadata(0)
		route_name = item.get_text(0)
	var course: String = _orqwa.course_from_route(_platform, link)
	if not course.is_empty():
		hide()
		course_wanted.emit(course)
		return
	var request: int = _orqwa.fetch_route(_platform, link)
	if request == 0:
		_say_not_a_route()
		return
	_request = request
	_fetching = true
	_route_name = route_name
	_show_ok()
	_say(tr("Fetching the route…"), UiTheme.MUTED)


func _on_fetched(request: int, path: String) -> void:
	# Closed meanwhile, by the rider or for a route that came another way: not wanted now.
	if request != _request or not _fetching or not visible:
		return
	_fetching = false
	hide()
	var route_name: String = _route_name
	if route_name.is_empty():
		route_name = OrqwaApp.suggested_course_name(path)
	route_chosen.emit(path, route_name)


func _on_failed(request: int, platform: String, message: String, reconnect: bool) -> void:
	if platform != _platform or request != _request:
		return
	_fetching = false
	_more.disabled = false
	_show_ok()
	if reconnect:
		message += " " + (tr("Connect %s again under Profile, Connected apps.") % _platform_name)
	_say(message, UiTheme.DANGER_TEXT)


## Without an account the dialog stays, for the link the rider copies there.
func _on_site_pressed() -> void:
	if not _link_only:
		hide()
	find_on_site.emit()


func _is_link() -> bool:
	var text: String = _search.text.strip_edges()
	return not text.is_empty() and _orqwa.is_route_link(_platform, text)


func _show_ok() -> void:
	get_ok_button().disabled = _fetching or (not _is_link() and _list.get_selected() == null)


func _say_not_a_route() -> void:
	_say(tr("This link does not point to a route on %s.") % _platform_name, UiTheme.DANGER_TEXT)


func _say(text: String, color: Color) -> void:
	_status.text = text
	_status.add_theme_color_override("font_color", color)
	_status.show()
