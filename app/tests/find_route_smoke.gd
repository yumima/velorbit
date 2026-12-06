extends SceneTree
## Headless check of Find on Ride with GPS (R324): a route that lands in the folder waited on
## is prepared as a course, named after the route, without a dialog. A temporary folder stands
## in for Downloads, so no browser opens. Needs no network: the import is cancelled once begun.
## Run: godot --headless --path app -s res://tests/find_route_smoke.gd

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
	var folder: String = OS.get_cache_dir().path_join("velorbit-find-smoke-%d" % OS.get_process_id())
	DirAccess.make_dir_recursive_absolute(folder)
	_write(folder.path_join("before.gpx"), ROUTE)

	orqwa.watch_downloads(folder)
	tab.set("_waiting_since", Time.get_ticks_msec())
	var waiting: Control = tab.get("_waiting")
	var name_edit: LineEdit = tab.get("_name_edit")
	waiting.show()
	tab.call("_on_waiting_tick")
	_check(_text(tab, "_pending").is_empty(), "a route there before the wait is not taken")
	var status: Label = tab.get("_status")
	_write(folder.path_join("broken.gpx"), "<gpx><trk>")
	tab.call("_on_waiting_tick")
	tab.call("_on_waiting_tick")
	_check(
		status.visible and status.text.begins_with("broken.gpx"),
		"a file that is no route is told: %s" % status.text
	)
	_check(waiting.visible, "and the wait goes on")
	_write(folder.path_join("Hawk Hill.gpx"), ROUTE)
	tab.call("_on_waiting_tick")
	_check(_text(tab, "_pending").is_empty(), "a download is taken only once its size holds")
	tab.call("_on_waiting_tick")
	_check(
		_text(tab, "_pending") == folder.path_join("Hawk Hill.gpx"),
		"the exported route is taken: %s" % _text(tab, "_pending")
	)
	_check(_text(tab, "_importing") == "gpx", "and prepared at once, without the name dialog")
	_check(not waiting.visible, "the wait ends")
	_check(name_edit.text == "Hawk Hill", "named after the route: %s" % name_edit.text)
	_check(not status.visible, "the message about the other file goes")
	tab.call("_cancel_loading")

	orqwa.watch_downloads(folder)
	waiting.show()
	tab.set("_waiting_since", Time.get_ticks_msec() - 31 * 60 * 1000)
	tab.call("_on_waiting_tick")
	_check(not waiting.visible and status.visible, "after half an hour the wait ends, and says so")
	for file: String in DirAccess.get_files_at(folder):
		DirAccess.remove_absolute(folder.path_join(file))
	DirAccess.remove_absolute(folder)
	if not _failed:
		print("FIND ROUTE SMOKE TEST PASSED")
	quit(1 if _failed else 0)


func _courses_tab(main: Control) -> Control:
	for node: Node in main.find_children("*", "", true, false):
		if node.get_script() == load("res://scenes/courses_tab.gd"):
			return node as Control
	return null


func _text(node: Node, property: String) -> String:
	var value: String = node.get(property)
	return value


func _write(path: String, text: String) -> void:
	var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	file.store_string(text)
	file.close()


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed = true
		push_error("FIND ROUTE SMOKE TEST FAILED: " + what)
