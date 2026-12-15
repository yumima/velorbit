extends SceneTree
## Headless checks of how the Devices page tells a shifter's sides (R407): green only while
## both work, amber with what keeps it while Zwift locks its left side, a padlock for its
## entry's dot, and the warning under the drawing of a shifter that locks.
## Run: godot --headless --path app -s res://tests/shifter_status_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	(
		tab
		. _on_devices_found(
			[
				{
					"index": 0,
					"name": "Zwift Ride",
					"kind": "controller",
					"model": "zwift_ride",
					"rssi": -50,
					"remembered": true,
				}
			]
		)
	)
	tab._expected["controller"] = "Zwift Ride"
	tab._on_device_connected("Zwift Ride")
	# A connected shifter is green only while both sides work (R407): amber, with what keeps it,
	# while Zwift locks its left side, and a padlock for its entry's dot.
	var shifter_state: Label = tab._state_labels["controller"]
	var entry: DeviceItem = tab._items[DevicesTab.CONTROLLER]
	var entry_dot: Panel = entry.get("_dot")
	var entry_lock: TextureRect = entry.get("_lock")
	var whole: Dictionary = {"side_left": "working", "side_right": "working", "firmware": "1.3.0"}
	tab._show_reading("controller", whole)
	_check(
		shifter_state.text == "Connected  Firmware 1.3.0",
		"both sides working, with the firmware: %s" % shifter_state.text
	)
	_check(entry_dot.visible and not entry_lock.visible, "a working shifter: a dot, no padlock")
	_check(
		shifter_state.get_theme_color("font_color") == UiTheme.SUCCESS_TEXT,
		"a working shifter is green"
	)
	var locked: Dictionary = whole.duplicate()
	locked["side_left"] = "locked"
	tab._show_reading("controller", locked)
	_check(
		shifter_state.text == "Left shifter locked by Zwift  Firmware 1.3.0",
		"a locked left side says so: %s" % shifter_state.text
	)
	_check(
		shifter_state.get_theme_color("font_color") == UiTheme.WARNING_TEXT,
		"connected but not working is amber"
	)
	_check(entry_lock.visible and not entry_dot.visible, "a locked side: a padlock for the dot")
	var silent: Dictionary = whole.duplicate()
	silent["side_left"] = "checking"
	tab._show_reading("controller", silent)
	_check(
		shifter_state.text == "Left shifter: no button reports  Firmware 1.3.0",
		"a side not yet known to work: %s" % shifter_state.text
	)
	_check(entry_dot.visible and not entry_lock.visible, "not locked: an amber dot")
	var entry_paint: StyleBoxFlat = entry_dot.get_theme_stylebox("panel")
	_check(entry_paint.bg_color == UiTheme.WARNING_TEXT, "amber: %s" % entry_paint.bg_color)
	_check(
		(
			ShifterStatus.limit({"left": "off", "right": "working"}) == "left_off"
			and ShifterStatus.limit({"left": "working", "right": "off"}) == "right_off"
			and ShifterStatus.limit({"left": "locked", "right": "locked"}) == "locked"
			and ShifterStatus.limit({}) == ""
		),
		"what keeps a shifter from working whole"
	)
	# A shifter whose left side Zwift locks is warned of under its drawing, whichever it is.
	var drawing: DeviceSketch = tab._sketches[DevicesTab.CONTROLLER]
	_check(drawing.note().is_empty(), "no warning under a shifter Zwift does not lock")
	var locking: Dictionary = whole.duplicate()
	locking["locks"] = true
	tab._show_reading("controller", locking)
	_check(
		drawing.note().begins_with("Left shifter locked by Zwift."),
		"the lock is warned of under the drawing: %s" % drawing.note()
	)
	_check(
		(
			ShifterStatus.lock_note("zwift_ride").contains("Synchronized shifting (Profile)")
			and ShifterStatus.lock_note("zwift_click_v2").contains("B shifts down")
			and ShifterStatus.lock_note("another") == ShifterStatus.LOCK_NOTE
		),
		"how each shifter shifts meanwhile"
	)
	tab._show_reading("controller", whole)
	_check(drawing.note().is_empty(), "the warning goes with the lock")
	# Each row of a pair's button lists fills the grid's columns: a cell too many in a heading's
	# row once put every choice under the wrong button.
	tab._show_buttons()
	for key: String in ["_left_mapping", "_button_mapping"]:
		var mapping: ButtonMapping = tab.get(key)
		var grid: GridContainer = mapping.find_children("*", "GridContainer", true, false)[0]
		var cells: Array[Node] = grid.get_children().filter(
			func(cell: Control) -> bool: return cell.visible
		)
		_check(cells.size() % grid.columns == 0, "%s: whole rows of %d" % [key, grid.columns])
		var first: Label = cells[2 * grid.columns] as Label
		_check(first != null and first.text == "Shift up", "%s: a row starts with its button" % key)
	if not _failed:
		print("SHIFTER STATUS SMOKE TEST PASSED")
	quit(1 if _failed else 0)


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("SHIFTER STATUS SMOKE TEST FAILED: " + what)
		_failed = true
