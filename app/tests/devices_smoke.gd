extends SceneTree
## Headless checks of the Devices tab: the shifter's buttons (#139, R75), how each row tells
## what its device is doing (R76), what stands beside it: the device's reading, or why
## connecting failed (R80), that the devices are each rider's own (R82), what a scan found
## (R107), and the phone remote (#228).
## Run: godot --headless --path app -s res://tests/devices_smoke.gd

const RIDE_RIGHT: Array[String] = [
	"Right shifter", "Shift up", "Shift down", "Drop button (RB)", "Lever (ZR)"
]
const RIDE_LEFT: Array[String] = [
	"Left shifter", "Shift up", "Shift down", "Drop button (LB)", "Lever (ZL)"
]

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_shifter_buttons()
	_device_states()
	_missed_devices()
	_found_devices()
	await _list_and_details()
	await _rider_devices()
	await _phone_remote()
	await _trainer_calibration()
	if not _failed:
		print("DEVICES SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## Every action the core offers for a shifter's buttons can be chosen by its label (#139),
## beside the shifter's drawing: a Zwift Click (R75) shows its two buttons with a press and a
## hold, no double press, a Click v2 (R77) its ten, + and − first, a Zwift Ride (R337) its
## fourteen and a Di2 its four channels with a double press too. The phone remote's open from
## the pen on its page (#228).
func _shifter_buttons() -> void:
	var actions: PackedStringArray = OrqwaApp.button_actions()
	for action: String in actions:
		_check(ButtonDialog.ACTION_LABELS.has(action), "a label for %s" % action)
	_check(actions.size() == ButtonDialog.ACTION_LABELS.size(), "no label for a gone action")
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	var mapping: ButtonMapping = tab.get("_button_mapping")
	var grid: GridContainer = mapping.find_children("*", "GridContainer", true, false)[0]
	var choices: Array[Node] = grid.find_children("*", "OptionButton", false, false)
	# A press, a hold and a double press of sixteen buttons, the most a shifter has (a Ride).
	_check(choices.size() == 16 * 3, "a choice per press of each button: %d" % choices.size())
	var press: OptionButton = choices[0]
	_check(press.item_count == 1 + actions.size(), "nothing or any action")
	_check(
		not mapping.visible, "nothing to set up without a shifter: the keyboard's keys are fixed"
	)
	var split: HalfSplit = mapping.get_parent() as HalfSplit
	_check(
		split != null and split.get_child(0) == tab._sketches[DevicesTab.CONTROLLER],
		"the drawing first, the buttons beside or under it"
	)
	tab._on_devices_found([_click()])
	_check(mapping.visible, "the Click found is set up beside its drawing")
	_check(grid.columns == 3, "a Click offers a press and a hold")
	var captions: PackedStringArray = _captions(grid)
	_check(captions == PackedStringArray(["Plus (+)", "Minus (−)"]), "its buttons: %s" % captions)
	_check(_shown_choices(grid) == 2 * 2, "a choice per press of each of its buttons")
	tab._on_devices_found([_click_v2()])
	_check(grid.columns == 3, "a Click v2 offers a press and a hold")
	# R407: a pair's right buttons right of its drawing, its left ones left of it.
	var left: ButtonMapping = tab.get("_left_mapping")
	var left_grid: GridContainer = left.find_children("*", "GridContainer", true, false)[0]
	captions = _captions(grid)
	var others: PackedStringArray = _captions(left_grid)
	_check(
		captions == PackedStringArray(["Right pod", "Plus (+)", "Y", "Z", "A", "B"]),
		"a Click v2's right pod, + first: %s" % captions
	)
	_check(
		others == PackedStringArray(["Left pod", "Minus (−)", "Up", "Down", "Left", "Right"]),
		"its left pod, − first: %s" % others
	)
	_check(
		_shown_choices(grid) + _shown_choices(left_grid) == 10 * 2,
		"a choice per press of each of its ten buttons"
	)
	tab._on_devices_found([_ride()])
	_check(grid.columns == 3, "a Zwift Ride offers a press and a hold")
	captions = _captions(grid)
	others = _captions(left_grid)
	_check(
		Array(captions.slice(0, 5)) == RIDE_RIGHT and captions.size() == 9,
		"a Ride's right controller, its paddles first, then its lever: %s" % captions
	)
	_check(
		Array(others.slice(0, 5)) == RIDE_LEFT and others.size() == 9,
		"its left controller likewise: %s" % others
	)
	_check(
		_shown_choices(grid) + _shown_choices(left_grid) == 16 * 2,
		"a choice per press of each of its sixteen buttons"
	)
	_check(left.visible, "the left list shows for a pair")
	mapping.show_shifter(ButtonDialog.DI2)
	_check(grid.columns == 4, "a Di2 offers a press, a hold and a double press")
	captions = _captions(grid)
	_check(captions.size() == 4 and captions[0] == "D-Fly channel 1", "its channels: %s" % captions)
	_check(_shown_choices(grid) == 4 * 3, "a choice per press of each channel")
	# No pen for the shifter any more; the phone remote keeps its own.
	var pens: Array[Button] = []
	for button: Button in tab.find_children("*", "Button", true, false):
		if button.tooltip_text == "Button mapping":
			pens.append(button)
	_check(pens.size() == 1, "a pen for the phone alone: %d" % pens.size())
	var dialog: ButtonDialog = tab.find_children("*", "ButtonDialog", true, false)[0]
	var phone_grid: GridContainer = dialog.find_children("*", "GridContainer", true, false)[0]
	var phone_pen: Button = pens[0]
	_check(not phone_pen.disabled, "the phone's buttons are set up with the remote off too")
	phone_pen.pressed.emit()
	_check(dialog.visible, "the phone's pen opens the dialog")
	_check(phone_grid.columns == 2, "a phone has presses only")
	captions = _captions(phone_grid)
	_check(
		captions.size() == 10 and captions[0] == "Big button 1" and captions[9] == "Row 4, right",
		"the two big buttons, then the grid row by row: %s" % captions
	)
	_check(_shown_choices(phone_grid) == 10, "a choice per button")
	dialog.hide()
	tab.free()


## The visible button captions of the assignments grid, in order. Hidden cells stay
## children: a row is a caption and a choice per kind of press.
static func _captions(grid: GridContainer) -> PackedStringArray:
	var captions: PackedStringArray = PackedStringArray()
	for i: int in range(0, grid.get_child_count(), 1 + ButtonDialog.PRESSES.size()):
		var caption: Label = grid.get_child(i) as Label
		if caption != null and caption.visible:
			captions.append(caption.text)
	return captions


static func _shown_choices(grid: GridContainer) -> int:
	var shown: int = 0
	for choice: OptionButton in grid.find_children("*", "OptionButton", false, false):
		if choice.visible:
			shown += 1
	return shown


## Each row says how its device is doing (R76), from the core's reports by name: connected,
## reconnecting after a drop, or not found at start, when it is shown by name to look again.
func _device_states() -> void:
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	var shifter: OptionButton = tab._options[DevicesTab.CONTROLLER]
	var states: Array[Node] = tab.find_children("*", "Label", true, false)
	_check(tab.state_of("controller") == "", "nothing chosen, nothing said")
	# A search per row looks for that kind alone: nothing of the kind found says so, and the
	# nearest one found is chosen.
	var searches: int = 0
	for button: Button in tab.find_children("*", "Button", true, false):
		if button.text == "Search":
			searches += 1
	_check(searches == 5, "a search per row: %d" % searches)
	tab._searching = "trainer"
	tab._on_devices_found([_click()])
	_check(tab.state_of("trainer") == "missing", "no trainer found by the trainer's search")
	tab._searching = "controller"
	tab._on_devices_found([_click()])
	_check(
		shifter.get_item_text(shifter.selected).begins_with("Zwift Click"),
		"the Click found by the shifter's search is chosen"
	)
	tab._on_devices_found([_click()])
	# Without the core, the Click is expected and waited for all the same.
	tab._expected["controller"] = "Zwift Click"
	tab._on_device_connected("Zwift Click")
	_check(tab.state_of("controller") == "connected", "connected once the core says so")
	_check(_shown(states, "Connected"), "the row says connected")
	tab._on_device_connected("KICKR CORE")
	_check(
		tab.state_of("controller") == "connected", "another device's report is not the shifter's"
	)
	_check(tab.state_of("trainer") != "connected", "another device's report is not the trainer's")
	tab._on_device_disconnected("Zwift Click")
	_check(tab.state_of("controller") == "reconnecting", "a drop is told while the driver looks")
	_check(_shown(states, "Reconnecting…"), "the row says reconnecting")
	# A failed attempt says why, until the device connects (R80).
	tab._on_device_failed("Zwift Click", "connecting timed out")
	_check(tab.state_of("controller") == "failed", "a failed attempt is told")
	_check(_shown(states, "Failed: connecting timed out"), "the row says why")
	tab._on_device_connected("Zwift Click")
	_check(_shown(states, "Connected"), "the reason is gone once connected")
	_check(not _shown(states, "Failed: connecting timed out"), "and not shown any more")
	# A connected device's reading stands beside it, in the units of its kind (R80).
	var trainer_state: Label = tab._state_labels["trainer"]
	tab._expected["trainer"] = "KICKR CORE"
	tab._set_state("trainer", "connected")
	tab._show_reading("trainer", {"power": 200.0, "cadence": 90.0, "heart_rate": null})
	_check(
		trainer_state.text == "Connected  200 W · 90 rpm",
		"power and cadence: %s" % trainer_state.text
	)
	tab._set_state("heart_rate", "connected")
	tab._show_reading("heart_rate", {"power": null, "cadence": null, "heart_rate": 142.0})
	var strap_state: Label = tab._state_labels["heart_rate"]
	_check(strap_state.text == "Connected  142 bpm", "the heart rate: %s" % strap_state.text)
	# Without a power meter or cadence sensor of their own, the trainer measures (R357).
	tab._show_trainer_measures({"power": 200.0, "cadence": 90.0})
	var power_state: Label = tab._state_labels["power_meter"]
	var cadence_state: Label = tab._state_labels["cadence"]
	_check(
		power_state.text == "From trainer  200 W" and cadence_state.text == "From trainer  90 rpm",
		"the trainer's power and cadence: %s / %s" % [power_state.text, cadence_state.text]
	)
	# Their entries show them connected, as their data comes in (R393).
	for role: String in [DevicesTab.POWER_METER, DevicesTab.CADENCE]:
		var dot: Panel = tab._items[role].get("_dot")
		var paint: StyleBoxFlat = dot.get_theme_stylebox("panel")
		_check(
			paint.bg_color == UiTheme.SUCCESS_TEXT,
			"%s from the trainer: a green dot (%s)" % [role, paint.bg_color]
		)
	tab._show_trainer_measures({})
	tab._set_state("trainer", "")
	tab._show_trainer_measures({})
	var power_dot: Panel = tab._items[DevicesTab.POWER_METER].get("_dot")
	var none: StyleBoxFlat = power_dot.get_theme_stylebox("panel")
	_check(none.bg_color.a == 0.0, "no trainer, no dot: %s" % none.bg_color)
	tab._set_state("trainer", "connected")
	tab._show_reading("trainer", {})
	_check(trainer_state.text == "Connected", "nothing beside a quiet trainer")
	tab._on_device_disconnected("KICKR CORE")
	tab._show_reading("trainer", {"power": 200.0, "cadence": 90.0, "heart_rate": null})
	_check(trainer_state.text == "Reconnecting…", "no reading beside a device that dropped")
	tab._on_remembered_missing(PackedStringArray(["Zwift Click"]))
	_check(tab.state_of("controller") == "missing", "not found at start")
	_check(_shown(states, "Not found"), "the row says not found")
	_check(
		shifter.get_item_text(shifter.selected) == "Zwift Click",
		"the device looked for is shown by name: %s" % shifter.get_item_text(shifter.selected)
	)
	tab.free()


## A scan that misses a device used last (asleep, out of reach) keeps it chosen, by name:
## not finding it is not choosing none, which would forget it. A strap found nearby is only
## chosen if the rider used it last: it may be another rider's (R82).
func _missed_devices() -> void:
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	var heart_rate: OptionButton = tab._options[DevicesTab.HEART_RATE]
	tab._expected["heart_rate"] = "Polar H9"
	tab._set_state("heart_rate", "connecting")
	var others_strap: Dictionary = {
		"index": 0,
		"name": "HRM-Pro",
		"kind": "heart_rate",
		"model": null,
		"rssi": -40,
		"remembered": false,
	}
	tab._on_devices_found([others_strap])
	_check(
		heart_rate.get_item_text(heart_rate.selected) == "Polar H9",
		"the strap missed stays chosen: %s" % heart_rate.get_item_text(heart_rate.selected)
	)
	tab._on_remembered_missing(PackedStringArray(["Polar H9"]))
	_check(tab.state_of("heart_rate") == "missing", "and is told not found")
	tab._expected.clear()
	tab._set_state("heart_rate", "")
	tab._on_devices_found([others_strap])
	_check(heart_rate.selected == 0, "a strap nearby is not chosen for the rider")
	tab.free()


## A scan lists what it found under it (R107, R342, R392): one device a line, in the rows' order
## and the nearest first within a kind, with what kind of device it is, its name, how well it is
## heard and a button to connect it. A device in use shows in its row only, never again in the
## list, nor does one its row is looking for.
func _found_devices() -> void:
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	var list: FoundDevices = tab.find_children("*", "FoundDevices", true, false)[0]
	_check(not list.visible, "nothing to list before a scan")
	var strap: Dictionary = {
		"index": 1,
		"name": "Polar H9",
		"kind": "heart_rate",
		"model": null,
		"rssi": -62,
		"remembered": false,
	}
	var near_trainer: Dictionary = {
		"index": 2,
		"name": "KICKR CORE",
		"kind": "trainer",
		"model": null,
		"rssi": -48,
		"remembered": false,
	}
	var far_trainer: Dictionary = {
		"index": 3,
		"name": "Tacx Neo 2T",
		"kind": "trainer",
		"model": null,
		"rssi": null,
		"remembered": false,
	}
	tab._on_devices_found([_click(), near_trainer, strap, far_trainer])
	_check(tab._scan_label.text == "4 found", "says so: %s" % tab._scan_label.text)
	_check(list.visible, "and lists them")
	var expected: PackedStringArray = PackedStringArray(
		[
			"Smart trainer | KICKR CORE | Strong signal | Connect",
			"Smart trainer | Tacx Neo 2T |  | Connect",
			"Heart-rate monitor | Polar H9 | Good signal | Connect",
			"Shifter | Zwift Click | Strong signal | Connect",
		]
	)
	_check(_lines(list) == expected, "what was found: %s" % _lines(list))
	# The strap connects: its row says so, and it leaves the list.
	tab._expected[DevicesTab.HEART_RATE] = "Polar H9"
	tab._set_state(DevicesTab.HEART_RATE, "connected")
	_check(not "\n".join(_lines(list)).contains("Polar H9"), "a device in use: %s" % _lines(list))
	# With the near trainer in use, the other one switches to it in one click; the trainer's row
	# says when the pedals' power counts instead of its own.
	tab._expected[DevicesTab.TRAINER] = "KICKR CORE"
	tab._set_state(DevicesTab.TRAINER, "connected")
	tab._set_state(DevicesTab.POWER_METER, "connected")
	_check(
		(
			_lines(list).slice(0, 1)
			== PackedStringArray(["Smart trainer | Tacx Neo 2T |  | Use instead"])
		),
		"switching trainers: %s" % _lines(list).slice(0, 1)
	)
	var trainer_state: String = tab._state_labels[DevicesTab.TRAINER].text
	_check(
		trainer_state == "Connected · power: power meter",
		"the row says where the power comes from: %s" % trainer_state
	)
	tab._set_state(DevicesTab.POWER_METER, "")
	# Not found, the row says so; the list does not repeat it.
	tab._set_state(DevicesTab.TRAINER, "missing")
	_check(
		not "\n".join(_lines(list)).contains("KICKR CORE"), "a missing trainer: %s" % _lines(list)
	)
	tab._expected.erase(DevicesTab.TRAINER)
	tab._expected.erase(DevicesTab.HEART_RATE)
	tab._set_state(DevicesTab.TRAINER, "")
	tab._set_state(DevicesTab.HEART_RATE, "")
	tab._on_devices_found([])
	_check(not list.visible, "nothing to list when nothing was found")
	_check(tab._scan_label.text == "0 found", "says so: %s" % tab._scan_label.text)
	tab.free()


## The list's lines, each cell's text joined.
static func _lines(list: FoundDevices) -> PackedStringArray:
	var cells: PackedStringArray = PackedStringArray()
	for cell: Node in list.get_children():
		if cell.is_queued_for_deletion():
			continue
		var text: String = cell.get("text")
		cells.append(text)
	var lines: PackedStringArray = PackedStringArray()
	for i: int in range(0, cells.size(), list.columns):
		lines.append(" | ".join(cells.slice(i, i + list.columns)))
	return lines


## Each rider has their own devices (R82): switching riders starts the rows afresh with the
## new rider's cadence source; saving the same rider leaves them as they are.
func _rider_devices() -> void:
	var orqwa: OrqwaApp = OrqwaApp.new()
	root.add_child(orqwa)
	await process_frame
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	tab.bind(orqwa)
	var cadence: OptionButton = tab._options[DevicesTab.CADENCE]
	var first: Dictionary = orqwa.profile()
	var first_id: String = first["id"]
	var before: String = orqwa.cadence_source()
	var other: String = "power_meter" if before != "power_meter" else "trainer"
	tab._set_state("controller", "connected")
	orqwa.save_profile(first_id, first)
	_check(tab.state_of("controller") == "connected", "saving the rider keeps the rows")
	var ben: Dictionary = first.duplicate()
	ben["name"] = "Ben (devices smoke test)"
	var ben_id: String = orqwa.save_profile("", ben)
	_check(tab.state_of("controller") == "", "another rider's rows start afresh")
	orqwa.set_cadence_source(other)
	orqwa.select_profile(first_id)
	_check(
		cadence.get_item_text(cadence.selected) == _cadence_label(before),
		"the first rider's cadence: %s" % cadence.get_item_text(cadence.selected)
	)
	orqwa.select_profile(ben_id)
	_check(
		cadence.get_item_text(cadence.selected) == _cadence_label(other),
		"Ben's cadence: %s" % cadence.get_item_text(cadence.selected)
	)
	orqwa.delete_profile(ben_id)
	var active: String = orqwa.profile()["id"]
	_check(active == first_id, "back to the first rider")
	tab.free()
	orqwa.free()


## The phone remote (#228): its page has a text for everything it says, and its row turns it
## on, showing the code to scan at once, and off again.
func _phone_remote() -> void:
	for key: String in OrqwaApp.phone_remote_words():
		_check(not RemoteDialog.page_text(key).is_empty(), "a text for the page's %s" % key)
	var orqwa: OrqwaApp = OrqwaApp.new()
	root.add_child(orqwa)
	await process_frame
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	tab.bind(orqwa)
	var toggle: CheckButton = tab.find_children("*", "CheckButton", true, false)[0]
	var dialog: RemoteDialog = tab.find_children("*", "RemoteDialog", true, false)[0]
	_check(not toggle.button_pressed, "off until the rider turns it on")
	toggle.button_pressed = true
	var remote: Dictionary = orqwa.phone_remote()
	var on: bool = remote["on"]
	_check(on, "on")
	_check(dialog.visible, "its code shows at once")
	var address: String = remote["address"]
	var code: TextureRect = dialog.find_children("*", "TextureRect", true, false)[0]
	_check(address.is_empty() or code.texture != null, "a code to scan for %s" % address)
	dialog.hide()
	toggle.button_pressed = false
	var off: bool = not orqwa.phone_remote()["on"]
	_check(off, "off again, for the next time too")
	tab.free()
	orqwa.free()


static func _cadence_label(source: String) -> String:
	var labels: Dictionary[String, String] = {
		"automatic": "Automatic", "trainer": "Trainer", "power_meter": "Power meter"
	}
	return labels[source]


## A scanned Zwift Click, remembered from last time.
static func _click() -> Dictionary:
	return {
		"index": 0,
		"name": "Zwift Click",
		"kind": "controller",
		"model": "zwift_click",
		"rssi": -50,
		"remembered": true,
	}


## A scanned Zwift Click v2, its pods as one device, remembered from last time.
static func _click_v2() -> Dictionary:
	return {
		"index": 0,
		"name": "Zwift Click v2",
		"kind": "controller",
		"model": "zwift_click_v2",
		"rssi": -50,
		"remembered": true,
	}


## A scanned Zwift Ride's controllers, as one device (R337).
static func _ride() -> Dictionary:
	return {
		"index": 0,
		"name": "Zwift Ride",
		"kind": "controller",
		"model": "zwift_ride",
		"rssi": -50,
		"remembered": true,
	}


static func _shown(labels: Array[Node], text: String) -> bool:
	for label: Label in labels:
		if label.visible and label.text == text:
			return true
	return false


## The devices listed with how each is doing, the one pressed in full (R393): beside the list
## where the tab is wide enough, else in a sheet over it, opened by pressing the device.
func _list_and_details() -> void:
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	var details: DeviceDetails = tab.get("_details")
	var items: Dictionary[String, DeviceItem] = tab.get("_items")
	_check(items.keys() == DevicesTab.ICONS.keys(), "every device listed: %s" % [items.keys()])
	# Room in the window for the clicks to land.
	var window_size: Vector2i = root.size
	root.size = Vector2i(1300, 800)
	tab.size = Vector2(1200, 700)
	await process_frame
	_check(details.beside() and details.is_visible_in_tree(), "wide: the details beside the list")
	_check(details.shown() == DevicesTab.TRAINER, "the trainer's first")
	_check(_marked(items[DevicesTab.TRAINER], "trainer"), "its entry marked, its icon too")
	# Its drawing and its setup side by side, each about half (R403).
	var setup: TrainerSetupPanel = tab.get("_trainer_setup")
	var trainer_split: HalfSplit = setup.get_parent() as HalfSplit
	_check(
		trainer_split != null and trainer_split.side_by_side(),
		"wide: the trainer's setup beside its drawing"
	)
	if trainer_split != null:
		var drawn: Control = trainer_split.get_child(0)
		_check(
			absf(drawn.size.x - setup.size.x) < 0.2 * trainer_split.size.x,
			"about half each: %s and %s" % [drawn.size, setup.size]
		)
	# What a scan found that is not in use lists under the list without widening the tab past
	# the start page in the smallest window (R94): the details stay beside it.
	var trainer: Dictionary = {
		"index": 2,
		"name": "KICKR CORE",
		"kind": "trainer",
		"model": null,
		"rssi": -48,
		"remembered": false,
	}
	tab._on_devices_found([_click(), trainer])
	tab.size = Vector2(920, 700)
	await process_frame
	_check(
		details.beside() and tab.size.x <= 920.0,
		"devices found listed, the tab still fits: %d" % tab.size.x
	)
	tab.size = Vector2(1200, 700)
	await process_frame
	_press_on(items[DevicesTab.HEART_RATE])
	_check(details.shown() == DevicesTab.HEART_RATE, "pressed, a device shows in full")
	_check(
		(
			tab._options[DevicesTab.HEART_RATE].is_visible_in_tree()
			and not tab._options[DevicesTab.TRAINER].is_visible_in_tree()
		),
		"its choice alone"
	)
	_check(items[DevicesTab.HEART_RATE].button_pressed, "its entry is marked")
	_check(
		(
			_marked(items[DevicesTab.HEART_RATE], "heart")
			and not _marked(items[DevicesTab.TRAINER], "trainer")
		),
		"the icon of the entry marked alone in the accent"
	)
	_press_on(items[DevicesTab.HEART_RATE])
	_check(_marked(items[DevicesTab.HEART_RATE], "heart"), "pressed again, it stays marked")
	# A connected strap with its battery: written under its drawing, not in its entry nor its
	# reading (R395, R401).
	tab._set_state(DevicesTab.HEART_RATE, "connected")
	tab._show_reading(DevicesTab.HEART_RATE, {"heart_rate": 120.0, "battery": 80})
	var strap: DeviceItem = items[DevicesTab.HEART_RATE]
	_check(
		not strap.tooltip_text.contains("80"), "the entry tells no battery: %s" % strap.tooltip_text
	)
	_check(tab._readings[DevicesTab.HEART_RATE] == "120 bpm", "the reading without it")
	var strap_sketch: DeviceSketch = tab._sketches[DevicesTab.HEART_RATE]
	_check(
		strap_sketch.battery_texts() == PackedStringArray(["Battery: 80 %"]),
		"the strap's battery under its drawing: %s" % strap_sketch.battery_texts()
	)
	strap_sketch.choose(strap_sketch.spots().size() - 1)
	_check(
		strap_sketch.caption() == "Battery: CR2032 coin cell behind the pod's cover.",
		"the cell says where it sits, not its level: %s" % strap_sketch.caption()
	)
	# A battery running down shows at once, the part picked still picked.
	tab._show_reading(DevicesTab.HEART_RATE, {"heart_rate": 120.0, "battery": 15})
	_check(
		strap_sketch.battery_texts() == PackedStringArray(["Battery: 15 %"]),
		"the level follows: %s" % strap_sketch.battery_texts()
	)
	_check(strap_sketch.caption().begins_with("Battery: CR2032"), "the part picked stays")
	# Let go, the strap's battery goes with it.
	tab._set_state(DevicesTab.HEART_RATE, "")
	_check(strap_sketch.battery_texts().is_empty(), "no battery once disconnected")
	# A long state stays inside the entry rather than running into its edge (R94).
	var shifter_item: DeviceItem = items[DevicesTab.CONTROLLER]
	shifter_item.show_device("Zwift Click v2", true, "connecting", "")
	await process_frame
	var row: Control = shifter_item.get_child(0)
	_check(
		row.get_global_rect().end.x <= shifter_item.get_global_rect().end.x - DeviceItem.PADDING,
		(
			"the entry holds its state: %s in %s"
			% [row.get_global_rect(), shifter_item.get_global_rect()]
		)
	)
	# A connected shifter stops advertising: the next scan keeps it by name, and so does its
	# entry, not dimmed as no shifter.
	tab._expected[DevicesTab.CONTROLLER] = "Zwift Click"
	tab._set_state(DevicesTab.CONTROLLER, "connected")
	tab._on_devices_found([trainer])
	var shifter_name: Label = shifter_item.get("_name")
	_check(
		(
			shifter_name.text == "Zwift Click"
			and shifter_name.get_theme_color("font_color") == UiTheme.TEXT
		),
		"a shifter kept by name: %s" % shifter_name.text
	)
	tab._expected.erase(DevicesTab.CONTROLLER)
	tab._set_state(DevicesTab.CONTROLLER, "")
	tab._reset_options()
	tab._set_state(DevicesTab.TRAINER, "missing")
	_check(
		items[DevicesTab.TRAINER].tooltip_text == "Not found",
		"a device not found says so: %s" % items[DevicesTab.TRAINER].tooltip_text
	)
	tab.size = Vector2(700, 700)
	await process_frame
	_check(not details.beside(), "narrow: the list alone")
	_check(not details.is_visible_in_tree(), "the details closed")
	_check(not items[DevicesTab.HEART_RATE].button_pressed, "no entry marked over the list")
	# A pair's batteries, such as a Click v2's pods, each by its side under the drawing.
	tab._set_state(DevicesTab.CONTROLLER, "connected")
	tab._show_reading(DevicesTab.CONTROLLER, {"battery_left": 80, "battery_right": 75})
	var pods: PackedStringArray = tab._sketches[DevicesTab.CONTROLLER].battery_texts()
	_check(
		pods == PackedStringArray(["Left battery: 80 %", "Right battery: 75 %"]),
		"a level per pod: %s" % pods
	)
	_check(not shifter_item.tooltip_text.contains("80"), "none in the entry")
	tab._set_state(DevicesTab.CONTROLLER, "")
	# The device shown last opens again too: a click, not a change of choice.
	_press_on(items[DevicesTab.HEART_RATE])
	await process_frame
	_check(details.is_visible_in_tree(), "pressed, a device opens over the list")
	_check(details.shown() == DevicesTab.HEART_RATE, "the one pressed")
	details.close()
	_press_on(items[DevicesTab.CONTROLLER])
	await process_frame
	_check(details.shown() == DevicesTab.CONTROLLER, "another one pressed")
	details.close()
	# In the sheet, the trainer's setup stands under its drawing.
	_press_on(items[DevicesTab.TRAINER])
	await process_frame
	await process_frame
	_check(
		details.shown() == DevicesTab.TRAINER and not trainer_split.side_by_side(),
		"in the sheet, the setup under the drawing"
	)
	# An exclusive sheet would keep the window from the dialogs opened from it: Godot lets one
	# exclusive child own a window, and the calibration would show without taking input.
	var sheet: AcceptDialog = details.get("_sheet")
	_check(not sheet.exclusive, "the sheet leaves the window to the dialogs it opens")
	# The phone remote's code as well: held by the sheet alone, the ride settings under it could
	# be closed with the code still showing over the ride.
	var remote_dialog: RemoteDialog = tab.find_children("*", "RemoteDialog", true, false)[0]
	_check(not sheet.is_ancestor_of(remote_dialog), "the remote's code hangs from the tab")
	details.close()
	tab.size = Vector2(1200, 700)
	await process_frame
	_check(details.beside() and details.is_visible_in_tree(), "wide again: beside the list")
	tab.free()
	root.size = window_size


## Whether `item` is marked and its icon, `icon`, drawn in the accent as a marked one's is.
static func _marked(item: DeviceItem, icon: String) -> bool:
	var drawn: TextureRect = item.get("_icon")
	return item.button_pressed and drawn.texture == UiIcons.texture(icon, 26, UiTheme.ACCENT_TEXT)


## A real click on `control`, as the rider's: the engine's button handling included.
func _press_on(control: Control) -> void:
	var press: InputEventMouseButton = InputEventMouseButton.new()
	press.button_index = MOUSE_BUTTON_LEFT
	press.position = control.get_global_rect().get_center()
	press.global_position = press.position
	press.pressed = true
	root.push_input(press, true)
	var release: InputEventMouseButton = press.duplicate()
	release.pressed = false
	root.push_input(release, true)


## Calibrating the trainer (R374): the gauge beside it works while it is connected, opens the
## calibration on the flat, and closing it early keeps nothing; a result reads in words.
func _trainer_calibration() -> void:
	var orqwa: OrqwaApp = OrqwaApp.new()
	root.add_child(orqwa)
	await process_frame
	var tab: DevicesTab = DevicesTab.new()
	root.add_child(tab)
	# As wide as the start page: the trainer's details beside the list, with its bike.
	tab.size = Vector2(1200, 700)
	tab.bind(orqwa)
	var gauge: Button = tab.get("_calibrate_button")
	_check(gauge.disabled, "no trainer, nothing to calibrate")
	var sketches: Dictionary[String, DeviceSketch] = tab.get("_sketches")
	_check(
		not sketches[DevicesTab.TRAINER].spots().is_empty(), "the trainer drawn as the tab binds"
	)
	orqwa.connect_fake_trainer(150.0, 85.0)
	for _frame: int in range(30):
		await process_frame
		if orqwa.trainer_connected():
			break
	tab._set_state("trainer", "connected")
	_check(not gauge.disabled, "the gauge calibrates the connected trainer")
	# Whether the trainer is calibrated shows on the button itself.
	_check(
		gauge.text == "Calibrate" and gauge.get_theme_color("font_color") == UiTheme.WARNING_TEXT,
		"not calibrated: an amber Calibrate: %s" % gauge.text
	)
	var shown: Button = Button.new()
	DeviceDetails.show_calibrated(shown, true, true)
	_check(
		shown.text == "Calibrated" and shown.get_theme_color("font_color") == UiTheme.SUCCESS_TEXT,
		"calibrated: a green Calibrated"
	)
	shown.free()
	var dialog: TrainerCalibrationDialog = tab.get("_calibration_dialog")
	gauge.pressed.emit()
	var state: Dictionary = orqwa.trainer_calibration_state()
	var step: String = state.get("step", "")
	_check(step == "flat", "it starts on the flat: %s" % state)
	dialog._process(0.0)
	var heading: Label = dialog.get("_heading")
	_check(heading.text == "Step 1 of 2: on the flat", "the dialog says where: %s" % heading.text)
	dialog.get_ok_button().pressed.emit()
	_check(orqwa.trainer_calibration_state().is_empty(), "closing ends it")
	_check(orqwa.trainer_calibration().is_empty(), "an unfinished calibration keeps nothing")
	var result: String = TrainerCalibrationDialog.result_text(
		{"rollout_m": 4.91, "ratio": 2.333, "mass_kg": 75.0}
	)
	_check(
		result.contains("4.91 m") and result.contains("2.33 : 1") and result.contains("75 kg"),
		result
	)
	# The bike is the rider's, under Profile alone (R393): Devices neither shows nor asks for it.
	tab._set_state("controller", "connected")
	await process_frame
	_check(
		tab.find_children("*", "BikeDrawing", true, false).is_empty(), "no bike drawn under Devices"
	)
	_check(tab.find_children("*", "BikeDialog", true, false).is_empty(), "nor asked for there")
	_device_sketches(tab, orqwa)
	_trainer_setup(tab, orqwa)
	tab.free()
	orqwa.free()


## The trainer's setup beside its drawing (R403): a new trainer starts on a single cog, its speed
## from cadence and gear, and each field the rider changes sets the trainer up at once, the
## difficulty offered only while the speed comes from power.
func _trainer_setup(tab: DevicesTab, orqwa: OrqwaApp) -> void:
	var panel: TrainerSetupPanel = tab.get("_trainer_setup")
	var before: Dictionary = orqwa.trainer_setup()
	tab._show_calibration(true)
	var heading: Label = panel.get("_heading")
	_check(heading.text.begins_with("Trainer setup: "), "named for its trainer: %s" % heading.text)
	var drivetrain: OptionButton = panel.get("_drivetrain")
	var speed: OptionButton = panel.get("_speed")
	var difficulty: SpinBox = panel.get("_difficulty")
	var chainring: SpinBox = panel.get("_chainring")
	var calibration: Label = panel.get("_calibration")
	# Not calibrated, the amber Calibrate says so; calibrated, the real gear shows what it
	# measured and the line under the fields the mass it brakes climbs for.
	_check(not calibration.visible, "nothing calibrated to tell: %s" % calibration.text)
	_check(
		(
			TrainerSetupPanel.calibration_text({"rollout_m": 4.91, "mass_kg": 75.0})
			== "Calibrated to brake climbs for 75 kg"
		),
		"the mass calibrated for"
	)
	_check(
		TrainerSetupPanel.calibration_text({"rollout_m": 4.91}).is_empty(),
		"a rollout alone is the real gear's to show"
	)
	_check(
		drivetrain.get_item_text(drivetrain.selected) == "Single cog: virtual gears",
		"a single cog first"
	)
	# The fake trainer brakes nothing: its speed starts on power, with the difficulty offered.
	_check(
		speed.get_item_text(speed.selected) == "From power, as on the road",
		"the fake trainer's speed from power: %s" % speed.get_item_text(speed.selected)
	)
	_check(_shown_in(panel, difficulty), "on power, the difficulty to set")
	speed.select(0)
	speed.item_selected.emit(0)
	var chosen: String = orqwa.trainer_setup()["speed"]
	_check(chosen == "cadence_and_gear", "cadence and gear chosen: %s" % chosen)
	_check(not _shown_in(panel, difficulty), "the whole road braked: no difficulty to set")
	_check(_shown_in(panel, chainring), "the real gear's teeth until measured")
	chainring.value = 46.0
	var teeth: int = orqwa.trainer_setup()["chainring"]
	_check(teeth == 46, "the chainring set: %d" % teeth)
	speed.select(1)
	speed.item_selected.emit(1)
	var source: String = orqwa.trainer_setup()["speed"]
	_check(source == "power", "the speed from power: %s" % source)
	_check(_shown_in(panel, difficulty), "the difficulty offered on power")
	difficulty.value = 60.0
	var share: float = orqwa.trainer_setup()["difficulty_pct"]
	_check(is_equal_approx(share, 60.0), "the difficulty set: %s" % share)
	drivetrain.select(1)
	drivetrain.item_selected.emit(1)
	var kind: String = orqwa.trainer_setup()["drivetrain"]
	_check(kind == "cassette", "a cassette: %s" % kind)
	_check(not _shown_in(panel, chainring), "a cassette's gear is the bike's own")
	_check(TrainerSetupPanel.trim_text(1.01).is_empty(), "a trim barely trimming says nothing")
	_check(
		(
			TrainerSetupPanel.trim_text(0.9)
			== "Brake trimmed by -10 % to match the road; calibrating measures it exactly"
		),
		"a trim in words: %s" % TrainerSetupPanel.trim_text(0.9)
	)
	orqwa.set_trainer_setup(before)
	tab._show_calibration(true)


## Each device is drawn in its details (R394): the trainer with the bike's cassette, the sensors,
## and each shifter's buttons where they sit with what they do on the bike ridden (R381): the
## keyboard's keys with no shifter chosen, a Zwift Ride's paddles as assigned, its chainring
## paddles shifting the cassette on a bike with one chainring. A spot tapped says what it is.
func _device_sketches(tab: DevicesTab, orqwa: OrqwaApp) -> void:
	var sketches: Dictionary[String, DeviceSketch] = tab.get("_sketches")
	_check(sketches.keys().size() == DevicesTab.ICONS.size(), "every device drawn")
	for role: String in [DevicesTab.POWER_METER, DevicesTab.CADENCE, DevicesTab.HEART_RATE]:
		_check(not sketches[role].spots().is_empty(), "%s drawn with its parts" % role)
	var drawing: DeviceSketch = sketches[DevicesTab.CONTROLLER]
	for role: String in sketches:
		# The trainer's and the shifter's beside what there is to set up on them, drawn first.
		var drawn: Control = sketches[role]
		if drawn.get_parent() is HalfSplit:
			_check(drawn.get_index() == 0, "%s: the drawing first" % role)
			drawn = drawn.get_parent() as Control
		var page: Node = drawn.get_parent()
		_check(
			drawn.get_index() == page.get_child_count() - 1,
			"%s: the sketch under its controls and state" % role
		)
	tab._show_sketches()
	var trainer: DeviceSketch = sketches[DevicesTab.TRAINER]
	var cassette: String = trainer.spots()[0]["text"]
	_check(cassette.begins_with("11-34 teeth"), "the trainer's cassette: %s" % cassette)
	_check(trainer.caption() == "Hover or tap a marked part.", "a hint until a part is picked")
	trainer.choose(0)
	_check(trainer.caption().begins_with("Cassette: 11-34"), "picked: %s" % trainer.caption())
	var locale: String = TranslationServer.get_locale()
	TranslationServer.set_locale("de")
	trainer.notification(Node.NOTIFICATION_TRANSLATION_CHANGED)
	var german: String = trainer.spots()[0]["text"]
	TranslationServer.set_locale(locale)
	trainer.notification(Node.NOTIFICATION_TRANSLATION_CHANGED)
	_check(german.begins_with("11-34 Zähne"), "redrawn in the language chosen: %s" % german)
	trainer.show_trainer(PackedInt32Array([16]))
	var single: String = trainer.spots()[0]["text"]
	_check(single.begins_with("16 teeth"), "a single cog: its own teeth: %s" % single)
	# A part picked stays picked while the tab draws the same sketch again, as it does
	# whenever the shifter's state or battery changes.
	tab._show_sketches()
	trainer.choose(1)
	var picked: String = trainer.caption()
	tab._render_state(DevicesTab.CONTROLLER)
	_check(trainer.caption() == picked, "a part picked stays: %s" % trainer.caption())
	var keyboard: String = (
		"↑ shift_up, ↓ shift_down, " + "Page Up chainring_outer, Page Down chainring_inner"
	)
	_check(_drawn(drawing, []) == keyboard, "no shifter: the keyboard: %s" % _drawn(drawing, []))
	tab._shifter.add_item("Zwift Ride")
	var index: int = tab._shifter.item_count - 1
	tab._shifter.set_item_metadata(index, 7)
	tab._shifter_models[7] = ButtonDialog.ZWIFT_RIDE
	tab._shifter.select(index)
	tab._show_buttons()
	var paddles: Array[String] = [
		"Left shift up", "Left shift down", "Right shift up", "Right shift down"
	]
	_check(drawing.spots().size() == 18, "a Zwift Ride's sixteen buttons and two batteries")
	tab._show_reading(DevicesTab.CONTROLLER, {"battery_left": 80, "battery_right": 15})
	drawing.choose(17)
	_check(
		drawing.caption() == "Right battery: CR2032 coin cell inside the controller.",
		"each controller's battery where it sits: %s" % drawing.caption()
	)
	_check(
		drawing.battery_texts() == PackedStringArray(["Left battery: 80 %", "Right battery: 15 %"]),
		"their levels under the drawing: %s" % drawing.battery_texts()
	)
	drawing.choose(-1)
	_check(
		(
			_drawn(drawing, paddles)
			== (
				"Left shift up chainring_outer, Left shift down chainring_inner,"
				+ " Right shift up cog_larger, Right shift down cog_smaller"
			)
		),
		(
			"a Zwift Ride shifts the chainring on the left, the cassette on the right: %s"
			% _drawn(drawing, paddles)
		)
	)
	var bike: Dictionary = {}
	for entry: Dictionary in orqwa.bikes():
		if entry.get("active", false):
			bike = entry
	bike["chainrings"] = PackedInt32Array([42])
	var id: String = bike.get("id", "")
	orqwa.save_bike(id, bike)
	# The bike changed under Profile: the paddles follow when Devices shows again.
	tab.hide()
	tab.show()
	_check(
		_drawn(drawing, paddles).begins_with(
			"Left shift up cog_smaller, Left shift down cog_larger"
		),
		"one chainring: the left paddles shift the cassette: %s" % _drawn(drawing, paddles)
	)
	# Given something else beside the drawing: the core keeps it and the drawing shows it.
	var mapping: ButtonMapping = tab.get("_button_mapping")
	var left_up: OptionButton = mapping._assignments[(2 - 1) * ButtonDialog.PRESSES.size()]
	for i: int in range(left_up.item_count):
		if left_up.get_item_metadata(i) == "shift_up":
			left_up.select(i)
			left_up.item_selected.emit(i)
	var kept: Array = orqwa.button_map(ButtonDialog.ZWIFT_RIDE)
	var left_up_kept: PackedStringArray = kept[1]
	_check(left_up_kept[0] == "shift_up", "the paddle's press kept: %s" % left_up_kept)
	_check(
		_drawn(drawing, paddles).begins_with("Left shift up shift_up"),
		"a paddle given something else shows it: %s" % _drawn(drawing, paddles)
	)
	# A Click tells presses and holds apart, not double presses: its notes name no double press,
	# whatever its button map keeps for one.
	drawing.show_buttons(ButtonDialog.ZWIFT_CLICK, orqwa.button_map(ButtonDialog.ZWIFT_CLICK), 2)
	for spot: Dictionary in drawing.spots():
		var said: String = spot["text"]
		_check(not said.contains("Double press"), "a Click has no double press: %s" % said)
	# The page scrolls on, with the pointer or a finger over a sketch.
	var canvas: Control = drawing.get_child(0)
	_check(canvas.mouse_filter == Control.MOUSE_FILTER_PASS, "a sketch passes the wheel on")
	tab._show_buttons()
	# Y (button 3) given an action on a hold only: drawn in it, the hold named.
	orqwa.assign_button(ButtonDialog.ZWIFT_RIDE, 3, 0, "")
	orqwa.assign_button(ButtonDialog.ZWIFT_RIDE, 3, 1, "next_camera")
	tab._button_dialog.visibility_changed.emit()
	var held: Dictionary = {}
	for spot: Dictionary in drawing.spots():
		held = spot if spot["name"] == "Y (right)" else held
	var held_action: String = held.get("action", "")
	var held_text: String = held.get("text", "")
	_check(
		held_action == "next_camera" and held_text == "Hold: Next camera",
		"a button given a hold only shows it: %s" % held
	)


## Whether `control` shows within `panel`, wherever the panel itself is.
static func _shown_in(panel: Control, control: Control) -> bool:
	var node: Control = control
	while node != null and node != panel:
		if not node.visible:
			return false
		node = node.get_parent() as Control
	return node == panel


## The sketch's spots named in `names` (all for none) as "name action", in `names`' order.
func _drawn(drawing: DeviceSketch, names: Array[String]) -> String:
	var shown: PackedStringArray = []
	var spots: Array[Dictionary] = drawing.spots()
	if names.is_empty():
		for spot: Dictionary in spots:
			shown.append("%s %s" % [spot["name"], spot["action"]])
		return ", ".join(shown)
	for wanted: String in names:
		for spot: Dictionary in spots:
			if spot["name"] == wanted:
				shown.append("%s %s" % [wanted, spot["action"]])
	return ", ".join(shown)


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("DEVICES SMOKE TEST FAILED: " + what)
		_failed = true
