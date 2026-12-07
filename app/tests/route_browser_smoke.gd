extends SceneTree
## Headless check of the rider's Ride with GPS routes in Courses (R335): the list shows the
## answer to its last request only, a further page adds to it, a collection replaces it, a
## pasted link can be ridden, and the route fetched is prepared as a course named after it.
## The platform's answers are given through OrqwaApp's signals: no network, no account.
## Run: godot --headless --path app -s res://tests/route_browser_smoke.gd

const MAIN_SCENE: String = "res://scenes/main.tscn"
const ROUTE: String = (
	'<gpx><trk><name>Hawk Hill</name><trkseg><trkpt lat="37.859" lon="-122.485"/>'
	+ '<trkpt lat="37.833" lon="-122.481"/></trkseg></trk></gpx>'
)

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var main: Control = (load(MAIN_SCENE) as PackedScene).instantiate()
	root.add_child(main)
	await process_frame
	var tab: Control = _courses_tab(main)
	var orqwa: OrqwaApp = tab.get("_orqwa")
	var finder: RwgpsFinder = tab.get("_rwgps")
	var browser: RouteBrowser = finder.get("_browser")
	var list: Tree = browser.get("_list")
	var more: Button = browser.get("_more")
	var search: LineEdit = browser.get("_search")
	var source: OptionButton = browser.get("_source")

	browser.open("rwgps", "Ride with GPS")
	var first: int = browser.get("_request")
	_check(first > 0, "opening asks for the rider's routes")
	orqwa.remote_routes.emit(first - 1, "rwgps", [_route("0", "Stale")], [], false)
	_check(_rows(list) == 0, "an answer to an earlier request is ignored")
	orqwa.remote_routes.emit(first + 1, "rwgps", [], [{"id": "c1", "name": "Alps"}], false)
	_check(source.item_count == 2, "collections join the source menu: %d" % source.item_count)
	orqwa.remote_routes.emit(first, "rwgps", [_route("1", "Hawk Hill")], [], true)
	_check(_rows(list) == 1 and more.visible, "the first page shows, with more to come")
	_check(list.get_root().get_child(0).get_text(2) == "12.0 km", "distance in the rider's units")
	_check(browser.get_ok_button().disabled, "nothing to ride before a route is picked")
	more.pressed.emit()
	orqwa.remote_routes.emit(browser.get("_request"), "rwgps", [_route("2", "Gurten")], [], false)
	_check(_rows(list) == 2 and not more.visible, "the next page adds to the list")

	source.select(1)
	source.item_selected.emit(1)
	orqwa.remote_routes.emit(browser.get("_request"), "rwgps", [_route("3", "Grimsel")], [], false)
	_check(_rows(list) == 1, "a collection's routes replace the list")

	search.text = "https://ridewithgps.com/routes/12345"
	search.text_changed.emit(search.text)
	_check(not browser.get_ok_button().disabled, "a pasted link can be ridden")
	browser.get_ok_button().pressed.emit()
	var fetching: bool = browser.get("_fetching")
	_check(fetching, "riding it fetches the route")
	_check(browser.get_ok_button().disabled, "once")

	var path: String = OS.get_cache_dir().path_join("velorbit-browser-%d.gpx" % OS.get_process_id())
	var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	file.store_string(ROUTE)
	file.close()
	orqwa.route_fetched.emit(browser.get("_request"), path)
	_check(not browser.visible, "the list closes once the route is here")
	_check(_text(tab, "_pending") == path, "and the route is taken: %s" % _text(tab, "_pending"))
	_check(_text(tab, "_importing") == "gpx", "prepared at once, without the name dialog")
	var name_edit: LineEdit = tab.get("_name_edit")
	_check(name_edit.text == "Hawk Hill", "named after the route: %s" % name_edit.text)
	tab.call("_cancel_loading")

	var courses: Array = orqwa.courses()
	var known: Dictionary = courses[0]
	var known_name: String = known["name"]
	browser.open("rwgps", "Ride with GPS")
	orqwa.remote_routes.emit(browser.get("_request"), "rwgps", [_route("4", known_name)], [], false)
	list.get_root().get_child(0).select(0)
	browser.get_ok_button().pressed.emit()
	var fetching_other: bool = browser.get("_fetching")
	_check(
		fetching_other, "a route that only shares a course's name is fetched, not mistaken for it"
	)
	browser.hide()

	browser.open("rwgps", "Ride with GPS")
	orqwa.remote_routes_failed.emit(browser.get("_request"), "rwgps", "Refused.", true)
	var status: Label = browser.get("_status")
	_check(
		status.text.begins_with("Refused.") and status.text.contains("again"),
		"a sign-in turned down says to connect again: %s" % status.text
	)
	browser.hide()

	# No account connected: the button asks for a link to a route shown to anyone (R341).
	finder.open()
	_check(browser.visible and browser.is_link_only(), "without an account a link is asked for")
	_check(not list.visible, "and no list of routes stands empty")
	_check(finder.picking(), "a file dropped meanwhile waits, as for any dialog")
	_check(browser.is_waiting_for_link(), "while a route exported meanwhile is still taken")
	search.text = "https://example.com/routes/5"
	search.text_changed.emit(search.text)
	_check(
		browser.get_ok_button().disabled and status.text.contains("does not point"),
		"a link elsewhere is told, not fetched: %s" % status.text
	)
	search.text = "https://ridewithgps.com/routes/45000000"
	search.text_changed.emit(search.text)
	_check(not browser.get_ok_button().disabled, "a route's link can be ridden")
	browser.hide()
	DirAccess.remove_absolute(path)
	if not _failed:
		print("ROUTE BROWSER SMOKE TEST PASSED")
	quit(1 if _failed else 0)


func _route(id: String, name: String) -> Dictionary:
	return {
		"id": id,
		"name": name,
		"place": "Marin, CA",
		"distance_m": 12000.0,
		"elevation_gain_m": 300.0,
		"url": "https://ridewithgps.com/routes/%s" % id,
	}


func _rows(list: Tree) -> int:
	return list.get_root().get_child_count()


func _courses_tab(main: Control) -> Control:
	for node: Node in main.find_children("*", "", true, false):
		if node.get_script() == load("res://scenes/courses_tab.gd"):
			return node as Control
	return null


func _text(node: Node, property: String) -> String:
	var value: String = node.get(property)
	return value


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed = true
		push_error("FAILED: " + what)
