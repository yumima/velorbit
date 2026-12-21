class_name DevicesTab
extends VBoxContainer
## Trainer, power meter, cadence, heart rate, shifter and phone remote (R5, R7, R41, R71, R72,
## R75, R76, #228), listed with their state; the one pressed drawn and set up in full (R393,
## R394): the trainer beside how it is set up (R403), the shifter beside what its buttons do.
## Chosen devices connect at once, the rider's own reconnect at start (R41, R82).

## The one Devices tab, for the ride settings to show during a ride (R390).
const GROUP: StringName = &"devices_tab"
const FAKE_TRAINER: int = DeviceChoices.FAKE_TRAINER
const NO_TRAINER: int = DeviceChoices.NO_TRAINER
## The share of the shifter's page the button mapping takes beside its drawing.
const SHIFTER_SETTINGS_SHARE: float = 0.72
const CADENCE_SOURCES: Dictionary[int, String] = DeviceChoices.CADENCE_SOURCES
## A device used last that the scan has not shown yet (reconnecting at start, or not found):
## shown by name so the rider knows what ORQWA is looking for; choosing it looks again.
const REMEMBERED: int = -9
const SCAN_SECONDS: float = 5.0
## Opening the tab again within this long does not scan again; the button does.
const AUTO_SCAN_GAP_MS: int = 30 * 1000
## How often a connected device's reading beside its row is refreshed (R80).
const READING_SECONDS: float = 0.5
## The device roles, by the core's name for each kind of device.
const TRAINER: String = "trainer"
const POWER_METER: String = "power_meter"
const CADENCE: String = "cadence"
const HEART_RATE: String = "heart_rate"
const CONTROLLER: String = "controller"
## The core's device kind each role's reading is asked for (R80); a shifter tells its battery.
const READING_KINDS: Dictionary[String, String] = {
	TRAINER: "trainer",
	POWER_METER: "power_meter",
	CADENCE: "cadence_sensor",
	HEART_RATE: "heart_rate",
	CONTROLLER: "controller",
}
# i18n-begin
## Each role's row caption, in the rows' order.
const CAPTIONS: Dictionary[String, String] = {
	TRAINER: "Trainer",
	POWER_METER: "Power meter",
	CADENCE: "Cadence",
	HEART_RATE: "Heart rate",
	CONTROLLER: "Shifter",
}
## What each role's device is, in the list of what a scan found (R342).
const KINDS: Dictionary[String, String] = {
	TRAINER: "Smart trainer",
	POWER_METER: "Power meter",
	CADENCE: "Cadence sensor",
	HEART_RATE: "Heart-rate monitor",
	CONTROLLER: "Shifter",
}
## How a row's device is doing (R76), by state.
const STATE_LABELS: Dictionary[String, String] = {
	"searching": "Searching…",
	"connecting": "Connecting…",
	"connected": "Connected",
	"reconnecting": "Reconnecting…",
	"missing": "Not found",
	"failed": "Failed",
	"waiting": "Waiting…",
	"locked": "Locked",
	"limited": "Partly working",
}
# i18n-end
## The phone remote's entry in the list (#228).
const REMOTE: String = "remote"
## Each entry's icon in the list (R393), in the list's order.
const ICONS: Dictionary[String, String] = {
	TRAINER: "trainer",
	POWER_METER: "power",
	CADENCE: "cadence",
	HEART_RATE: "heart",
	CONTROLLER: "shifter",
	REMOTE: "phone",
}
## How wide the list is beside the details (R393), in interface units.
const LIST_WIDTH: float = 340.0
## The core's name for the fake trainer, as its connection is reported.
const FAKE_TRAINER_NAME: String = "Fake trainer"

var _orqwa: OrqwaApp
## The rider whose devices the rows show (R82), by id.
var _rider: String = ""
var _scan_button: Button = Button.new()
var _scan_label: Label = Label.new()
## The other devices the last scan found, each to connect (R342, R392).
var _found_list: FoundDevices = FoundDevices.new()
## When the last scan began, in milliseconds since start; 0 before the first.
var _scanned_at: int = 0
## The devices the last scan found, as the core reported them.
var _found: Array = []
var _trainer: OptionButton = OptionButton.new()
var _heart_rate: OptionButton = OptionButton.new()
## Power pedals or a crank power meter, whose power counts over the trainer's (R71).
var _power_meter: OptionButton = OptionButton.new()
## Where the cadence comes from (R72): a device that measures it, or a cadence sensor.
var _cadence: OptionButton = OptionButton.new()
## A shifter's buttons beside its drawing; the phone remote's behind its page's pen (#228).
var _shifter: OptionButton = OptionButton.new()
## A shifter's buttons: all, or a pair's right ones, its left ones across the drawing.
var _button_mapping: ButtonMapping = ButtonMapping.new(true, "right")
var _left_mapping: ButtonMapping = ButtonMapping.new(true, "left")
## How the connected shifter's sides are doing, as the core tells (R407).
var _shifter_status: ShifterStatus = ShifterStatus.new()
var _button_dialog: ButtonDialog = ButtonDialog.new()
## Calibrates the connected trainer (R374): the gauge beside its row.
var _calibrate_button: Button = Button.new()
var _calibration_dialog: TrainerCalibrationDialog = TrainerCalibrationDialog.new()
## How the trainer is set up (R403), with what calibrating it found.
var _trainer_setup: TrainerSetupPanel = TrainerSetupPanel.new()
## Whether the setup shown is the connected trainer's: read again as that changes, not with
## every reading, which would undo a figure being typed.
var _setup_connected: bool = false
## Each device drawn in its details (R394); the shifter's and the remote's buttons with what they
## do on the bike ridden (R381). The bike itself is the rider's, under Profile (R393).
var _sketches: Dictionary[String, DeviceSketch] = {}
## Which shifter each scanned one is, by its index: the core's name for the model.
var _shifter_models: Dictionary[int, String] = {}
## The scanned devices' names by index, as the core reports their connections.
var _names: Dictionary[int, String] = {}
## Each role's choice, and the label beside it telling how the device is doing (R76).
var _options: Dictionary[String, OptionButton] = {}
var _state_labels: Dictionary[String, Label] = {}
var _states: Dictionary[String, String] = {}
## A search button per role, looking for that kind of device alone (R76).
var _search_buttons: Dictionary[String, Button] = {}
## The role whose search is under way, "" for none or a scan for all.
var _searching: String = ""
## The name of the device each role waits for or has, to match the core's reports.
var _expected: Dictionary[String, String] = {}
## Why a role's connection failed, and the reading beside Connected, as last rendered (R80).
var _reasons: Dictionary[String, String] = {}
var _readings: Dictionary[String, String] = {}
var _since_reading: float = 0.0
var _status: Label = Label.new()
## The list of devices with the scan under it; the one pressed beside or over it (R393).
var _list_column: VBoxContainer = VBoxContainer.new()
var _items: Dictionary[String, DeviceItem] = {}
var _details: DeviceDetails = DeviceDetails.new()
## Each device's batteries as last told, for its sketch (R97, R395).
## Power and cadence the trainer gives with no device of their own (R357): shown connected.
var _from_trainer: Dictionary[String, bool] = {}
var _batteries: Dictionary[String, Dictionary] = {}
## The phone remote (#228), the last row.
var _remote: PhoneRemoteRow = PhoneRemoteRow.new()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_orqwa.devices_found.connect(_on_devices_found)
	_orqwa.device_connected.connect(_on_device_connected)
	_orqwa.device_disconnected.connect(_on_device_disconnected)
	_orqwa.device_failed.connect(_on_device_failed)
	_orqwa.remembered_missing.connect(_on_remembered_missing)
	_orqwa.failed.connect(func(_message: String) -> void: _scan_button.disabled = false)
	_orqwa.profile_changed.connect(_on_profile_changed)
	_rider = _orqwa.profile().get("id", "")
	_button_dialog.bind(orqwa)
	_button_mapping.bind(orqwa)
	_left_mapping.bind(orqwa)
	_trainer_setup.bind(orqwa)
	_select_cadence_source()
	_reconnect_remembered()
	_remote.bind(orqwa)
	_show_sketches()


## Connects the chosen devices, as choosing them already did; false if the trainer cannot be.
func connect_selected() -> bool:
	var connected: bool = true
	for role: String in _options:
		connected = _choose(role) and connected
	return connected


## How the role's device is doing: "" (none chosen), "connecting", "connected",
## "reconnecting", "missing" or "failed".
func state_of(role: String) -> String:
	return _states.get(role, "")


func _init() -> void:
	add_to_group(GROUP)
	add_theme_constant_override("separation", 16)
	var heading: Label = Label.new()
	heading.text = tr("Devices")
	heading.add_theme_font_size_override("font_size", 22)
	add_child(heading)
	var note: Label = Label.new()
	note.text = tr("Scans on open. Saved devices reconnect automatically.")
	note.add_theme_color_override("font_color", UiTheme.MUTED)
	add_child(note)
	var split: HBoxContainer = HBoxContainer.new()
	split.add_theme_constant_override("separation", 20)
	_list_column.add_theme_constant_override("separation", 8)
	split.add_child(_list_column)
	add_child(split)
	for role: String in ICONS:
		var item: DeviceItem = DeviceItem.new(ICONS[role], _caption(role))
		item.pressed.connect(func() -> void: _show_details(role, true))
		_list_column.add_child(item)
		_items[role] = item
	for role: String in CAPTIONS:
		var option: OptionButton = _options_by_role()[role]
		_options[role] = option
		# The trainer's button calibrates it (R374).
		var tool: Button = null
		if role == TRAINER:
			tool = DeviceDetails.tool_button(
				_calibrate_button,
				"gauge",
				tr("Calibrate: 1 min steady pedalling measures rollout and climb braking")
			)
			_calibrate_button.pressed.connect(func() -> void: _calibration_dialog.calibrate(_orqwa))
		# Looks for this kind of device alone and connects the nearest one found (R76).
		var search: Button = Button.new()
		search.text = tr("Search")
		search.pressed.connect(func() -> void: _on_search(role))
		_search_buttons[role] = search
		var state: Label = Label.new()
		_state_labels[role] = state
		_states[role] = ""
		var page: VBoxContainer = DeviceDetails.controls(option, tool, search, state)
		_details.add_page(role, CAPTIONS[role], _sketched(role, page))
	_details.add_page(REMOTE, _caption(REMOTE), _sketched(REMOTE, _remote.page()))
	_remote.hang_dialog(self)
	_remote.refreshed.connect(
		func(state: String, text: String) -> void:
			var on: bool = state in ["connected", "waiting"]
			_items[REMOTE].show_device(tr("On") if on else tr("Off"), on, state, text)
	)
	# When neither the reconnect at start nor a row's search found a device: everything at once.
	var scan_row: VBoxContainer = VBoxContainer.new()
	scan_row.add_theme_constant_override("separation", 8)
	_scan_button.text = tr("Scan for devices")
	_scan_button.custom_minimum_size = Vector2(0, 44)
	_scan_button.pressed.connect(_on_scan_pressed)
	scan_row.add_child(_scan_button)
	_scan_label.text = tr("Wake devices before scanning.")
	_scan_label.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_scan_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scan_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	scan_row.add_child(_scan_label)
	var gap: Control = Control.new()
	gap.custom_minimum_size = Vector2(0, 6)
	_list_column.add_child(gap)
	_list_column.add_child(scan_row)
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.add_theme_color_override("font_color", Color(1, 0.55, 0.45))
	_list_column.add_child(_status)
	_found_list.hide()
	_found_list.connect_wanted.connect(_on_connect_wanted)
	# Full width under list and details: in the list its lines would widen the tab past a small
	# window (R94). The start page scrolls the whole tab, so the list never scrolls on its own.
	add_child(_found_list)
	_details.fit(0.0, split, self)
	resized.connect(func() -> void: _fit(split))
	_show_details(TRAINER, false)
	visibility_changed.connect(_scan_when_shown)
	# The bike ridden may have changed under Profile meanwhile.
	visibility_changed.connect(
		func() -> void:
			if is_visible_in_tree():
				_show_sketches()
				_show_calibration(true)
			else:
				_details.close()
	)
	_trainer.item_selected.connect(func(_index: int) -> void: _choose_trainer())
	_power_meter.tooltip_text = tr("Pedal or crank power meter; replaces trainer power and cadence")
	_power_meter.item_selected.connect(func(_index: int) -> void: _choose_power_meter())
	_cadence.tooltip_text = tr("Automatic: sensor, then power meter, then trainer")
	_cadence.item_selected.connect(func(_index: int) -> void: _choose_cadence())
	_heart_rate.item_selected.connect(func(_index: int) -> void: _choose_heart_rate())
	_shifter.tooltip_text = tr(
		"Zwift Ride, Click, Click v2, or Di2 (D-Fly channels, set in E-TUBE)"
	)
	_shifter.item_selected.connect(
		func(_index: int) -> void:
			_choose_shifter()
			_show_buttons()
	)
	_reset_options()
	add_child(_button_dialog)
	# The rider may have given the buttons something else.
	_button_dialog.visibility_changed.connect(_show_sketches)
	_button_mapping.assigned.connect(_show_sketches)
	_left_mapping.assigned.connect(_show_sketches)
	_list_column.add_child(_remote)
	_remote.buttons_wanted.connect(
		func() -> void: _button_dialog.open(ButtonDialog.PHONE_REMOTE, OrqwaApp.phone_remote_name())
	)
	add_child(_calibration_dialog)
	# Calibrating measured the rollout and the braking: the setup shows them.
	_calibration_dialog.closed.connect(func() -> void: _show_calibration(true))


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		DeviceChoices.label(_options)
		_scan_button.text = tr("Scan for devices")
		for role: String in _states:
			_render_state(role)


## The devices used last reconnect in the background (R41), shown by name until found.
func _reconnect_remembered() -> void:
	if _orqwa.reconnect_remembered():
		_set_searching(true)
		_show_scan(tr("Reconnecting…"))
	_show_remembered()
	# The rider's choices, a new rider's too, whether or not any of their devices reconnect.
	_show_items()


## Another rider rides (R82): the rows start afresh and the rider's own devices reconnect as at
## start. Saving the same rider changes nothing here.
func _on_profile_changed() -> void:
	var rider: String = _orqwa.profile().get("id", "")
	if rider == _rider:
		return
	_rider = rider
	_searching = ""
	_expected.clear()
	for role: String in _states:
		_set_state(role, "")
	_status.text = ""
	_show_scan(tr("Wake devices before scanning."))
	_reset_options()
	_reconnect_remembered()
	# Their trainer, set up as they left it, until one connects.
	_show_calibration(true)


## Reconnects the devices not connected (R342, R69) and lists what is nearby; connected devices
## keep their link.
func _on_scan_pressed() -> void:
	_scanned_at = Time.get_ticks_msec()
	for role: String in _states:
		if _states[role] in ["missing", "failed", "reconnecting"]:
			_set_state(role, "connecting")
	_set_searching(true)
	_show_scan(tr("Scanning…"))
	_status.text = ""
	if not _orqwa.reconnect_devices():
		_orqwa.scan(SCAN_SECONDS)


## Looks for devices of the row's kind (R76): the nearest one found is chosen and connected.
func _on_search(role: String) -> void:
	if _orqwa == null:
		return
	_searching = role
	_scanned_at = Time.get_ticks_msec()
	_set_state(role, "searching")
	_set_searching(true)
	_status.text = ""
	_orqwa.scan(SCAN_SECONDS)


## One search at a time: the buttons wait for the scan to end.
func _set_searching(on: bool) -> void:
	_scan_button.disabled = on
	for button: Button in _search_buttons.values():
		button.disabled = on


func _on_devices_found(devices: Array) -> void:
	_set_searching(false)
	var without_trainer: bool = _rides_without_trainer()
	_reset_options()
	var own: int = 0
	var remembered: Array[int] = []
	for device: Dictionary in devices:
		var index: int = device["index"]
		if device["remembered"]:
			remembered.append(index)
		var label: String = device["name"]
		_names[index] = device["name"]
		if device["rssi"] != null:
			label += "  (%d dBm)" % device["rssi"]
		var kind: String = device["kind"]
		var option: OptionButton = _heart_rate
		if kind == "trainer":
			option = _trainer
		elif kind == "power_meter":
			option = _power_meter
		elif kind == "cadence_sensor":
			option = _cadence
		elif kind == "controller":
			option = _shifter
			_shifter_models[index] = device["model"]
		option.add_item(label)
		option.set_item_metadata(option.item_count - 1, index)
		if device.get("part_of", "") == "":
			own += 1
	_found = devices
	_show_scan(tr("%d found") % own, devices)
	# The devices used last, else a real trainer over the fake one; a power meter or strap only
	# when used last: nearby ones may be another rider's (R82).
	DeviceChoices.select_trainer(_trainer, without_trainer)
	for option: OptionButton in [_trainer, _power_meter, _cadence, _heart_rate, _shifter]:
		for i: int in range(option.item_count):
			var index: int = option.get_item_metadata(i)
			if remembered.has(index):
				option.select(i)
	# A row's search takes the nearest device of its kind, unless one used last was found.
	var searched: String = _searching
	_searching = ""
	var found: bool = true
	if not searched.is_empty():
		var option: OptionButton = _options[searched]
		var first: int = DeviceItem.first_scanned(option)
		found = first >= 0
		var chosen: int = option.get_item_metadata(option.selected)
		if found and not remembered.has(chosen):
			option.select(first)
	# Chosen is connected (R76). A device the scan missed stays its row's choice by name:
	# missing it is not the rider choosing none, which would forget it.
	for role: String in _options:
		var kept: String = _expected.get(role, "")
		if (
			(role == searched and found)
			or kept.is_empty()
			or kept == FAKE_TRAINER_NAME
			or DeviceChoices.lists(_options[role], _names, kept)
		):
			if role == searched:
				DeviceChoices.leave_linked(_orqwa, _options[role], role, _states)
			_choose(role)
		else:
			_show_placeholder(role, kept)
	_show_buttons()
	# A device kept by name changes its choice but not its state.
	_show_items()
	if not searched.is_empty() and not found:
		_set_state(searched, "missing")


## Says how the scan for all devices is doing; a result lists what it `found` (R342).
func _show_scan(text: String, found: Array = []) -> void:
	_scan_label.text = text
	if not found.is_empty():
		_found = found
	_show_found()


## Looks for devices as the tab opens (R342), unless it looked a moment ago or is looking now.
func _scan_when_shown() -> void:
	if not is_visible_in_tree() or _orqwa == null or _scan_button.disabled:
		return
	if _scanned_at > 0 and Time.get_ticks_msec() - _scanned_at < AUTO_SCAN_GAP_MS:
		return
	_on_scan_pressed()


## Lists, in the rows' order, the devices the last scan found and those connected that it did
## not hear (a connected device stops advertising), each with how it is doing.
func _show_found() -> void:
	var kinds: Array[Dictionary] = []
	for role: String in KINDS:
		# The row shows its own device and how it is doing: the list has only the others.
		var held: String = _expected.get(role, "")
		kinds.append(
			{"role": role, "device": READING_KINDS[role], "kind": tr(KINDS[role]), "held": held}
		)
	_found_list.show_found(_found, kinds, _covered_by)
	_show_items()


## Connects a device from the list as its row's choice, as choosing it in the row does.
func _on_connect_wanted(role: String, index: int) -> void:
	if DeviceChoices.select(_options[role], index) and _choose(role) and role == CONTROLLER:
		_show_buttons()


## The core reported a device connected: the row waiting for it shows so. A row that shows
## the device without waiting for it (connected from elsewhere, e.g. the ride settings) too.
func _on_device_connected(device_name: String) -> void:
	if device_name == OrqwaApp.phone_remote_name():
		_remote.refresh()
		return
	var told: bool = false
	for role: String in _expected:
		if _expected[role] == device_name:
			_set_state(role, "connected")
			told = true
	if told:
		return
	for role: String in _options:
		if _selected_name(role) == device_name:
			_expected[role] = device_name
			_set_state(role, "connected")


## The name of the device the role's choice shows, "" for none or a fixed choice.
func _selected_name(role: String) -> String:
	var chosen: int = _chosen(role)
	if role == TRAINER and chosen == FAKE_TRAINER:
		return FAKE_TRAINER_NAME
	if chosen == REMEMBERED:
		var option: OptionButton = _options[role]
		return option.get_item_text(option.selected)
	return _names.get(chosen, "")


## A device dropped; its driver keeps looking for it.
func _on_device_disconnected(device_name: String) -> void:
	if device_name == OrqwaApp.phone_remote_name():
		_remote.refresh()
		return
	for role: String in _expected:
		if _expected[role] == device_name:
			_set_state(role, "reconnecting")


## An attempt to connect failed (R80): the row waiting for the device says why, while the
## driver tries again; the next report of a connection clears it.
func _on_device_failed(device_name: String, reason: String) -> void:
	for role: String in _expected:
		if _expected[role] == device_name:
			_reasons[role] = reason
			_set_state(role, "failed")


## Twice a second, a connected device's reading is shown beside it (R80).
func _process(delta: float) -> void:
	if _orqwa == null:
		return
	_since_reading += delta
	if _since_reading < READING_SECONDS:
		return
	_since_reading = 0.0
	for role: String in READING_KINDS:
		if _states[role] == "connected":
			_show_reading(role, _orqwa.device_reading(READING_KINDS[role]))
	var connected: bool = _states[TRAINER] == "connected"
	_show_trainer_measures(_orqwa.device_reading(READING_KINDS[TRAINER]) if connected else {})


## The trainer's own power and cadence (R357): with no power meter or cadence sensor of their
## own, those rows say the connected trainer measures them, with its `trainer` reading.
func _show_trainer_measures(trainer: Dictionary) -> void:
	var power_meter_free: bool = _states[POWER_METER] not in ["connected", "connecting"]
	for role: String in [POWER_METER, CADENCE]:
		if STATE_LABELS.has(_states[role]):
			_set_from_trainer(role, false)
			continue  # its own device, or one being looked for
		var value: Variant = trainer.get("power" if role == POWER_METER else "cadence")
		var by_trainer: bool = (
			_states[TRAINER] == "connected"
			and (
				role == POWER_METER
				or (power_meter_free and CADENCE_SOURCES.get(_chosen(CADENCE), "") != "power_meter")
			)
		)
		var text: String = tr("From trainer") if by_trainer else ""
		if by_trainer and value != null:
			var number: float = value
			text += "  " + (tr("%d W") if role == POWER_METER else tr("%d rpm")) % roundi(number)
		DeviceItem.paint_state(_state_labels[role], "connected" if by_trainer else "", text)
		_set_from_trainer(role, by_trainer)


## Whether the trainer gives the role's readings; its entry follows when that changes.
func _set_from_trainer(role: String, on: bool) -> void:
	if _from_trainer.get(role, false) == on:
		return
	_from_trainer[role] = on
	_show_item(role)


## Shows what the role's device reports (power, cadence, heart rate; nothing while quiet) and
## its batteries where it tells (R97).
func _show_reading(role: String, reading: Dictionary) -> void:
	var told: bool = role == CONTROLLER and _shifter_status.take(reading)
	var text: String = DeviceItem.reading_text(role, reading)
	var batteries: Dictionary = DeviceItem.battery_levels(reading)
	if _readings.get(role, "") == text and _batteries.get(role, {}) == batteries and not told:
		return
	_batteries[role] = batteries
	if text.is_empty():
		_readings.erase(role)
	else:
		_readings[role] = text
	_render_state(role)
	if told:
		_sketches[CONTROLLER].show_note(_shifter_status.note(_shifter_model()))


## The reconnect at start missed some devices (R41): their rows say so, by name, and
## choosing one of them looks again.
func _on_remembered_missing(names: PackedStringArray) -> void:
	for role: String in _expected:
		var expected: String = _expected[role]
		if names.has(expected):
			_set_state(role, "missing")
			_show_placeholder(role, expected)
	_status.text = tr("Wake missing devices, then scan again.")


## While the devices used last reconnect at start, their rows show their names and that
## ORQWA is looking for them, before any scan has filled the choices.
func _show_remembered() -> void:
	var roles: Dictionary[String, String] = {
		"trainer": TRAINER,
		"power_meter": POWER_METER,
		"cadence_sensor": CADENCE,
		"heart_rate": HEART_RATE,
		"controller": CONTROLLER,
	}
	for device: Dictionary in _orqwa.devices():
		var role: String = roles.get(device["kind"], "")
		if role.is_empty():
			continue
		var device_name: String = device["name"]
		_expected[role] = device_name
		_set_state(role, "connected" if device["state"] == "connected" else "connecting")
		# The fake trainer, kept from the rider before, has its own choice.
		if role == TRAINER and device_name == FAKE_TRAINER_NAME:
			_trainer.select(0)
		else:
			_show_placeholder(role, device_name)
	if _rides_without_trainer():
		DeviceChoices.select(_trainer, NO_TRAINER)
		_show_item(TRAINER)


## Whether the rider rides on a power meter alone (R422): they chose no trainer, or use a power
## meter and no trainer yet. The fake one counts only if they chose it beside the meter.
func _rides_without_trainer() -> bool:
	return (
		_chosen(TRAINER) == NO_TRAINER
		or (_expected.has(POWER_METER) and not _expected.has(TRAINER))
	)


## Shows `device_name` as the role's choice although the scan has not listed it.
func _show_placeholder(role: String, device_name: String) -> void:
	var option: OptionButton = _options[role]
	DeviceChoices.remove(option, REMEMBERED)
	option.add_item(device_name)
	option.set_item_metadata(option.item_count - 1, REMEMBERED)
	option.select(option.item_count - 1)
	_show_item(role)


## What the role's choice is: a scan index, a fixed choice, or [constant REMEMBERED].
func _chosen(role: String) -> int:
	var selected: Variant = _options[role].get_selected_metadata()
	return -1 if selected == null else selected


## Connects the role's choice at once (R76); false only for a trainer that cannot be.
func _choose(role: String) -> bool:
	match role:
		TRAINER:
			return _choose_trainer()
		POWER_METER:
			_choose_power_meter()
		CADENCE:
			_choose_cadence()
		HEART_RATE:
			_choose_heart_rate()
		CONTROLLER:
			_choose_shifter()
	return true


## Connects the chosen trainer at once (R76): the fake one, or a scanned one.
func _choose_trainer() -> bool:
	if _orqwa == null:
		return false
	var chosen: int = _chosen(TRAINER)
	if chosen == REMEMBERED:
		return _look_again(TRAINER)
	if chosen == NO_TRAINER:
		return _ride_without_trainer()
	var expected: String = FAKE_TRAINER_NAME if chosen == FAKE_TRAINER else _names.get(chosen, "")
	if _keeps(TRAINER, expected):
		return true
	_expected[TRAINER] = expected
	var connecting: bool = (
		_orqwa.connect_fake_trainer(200.0, 90.0)
		if chosen == FAKE_TRAINER
		else _orqwa.connect_trainer(chosen)
	)
	_set_state(TRAINER, "connecting" if connecting else "failed")
	_drop_moved(TRAINER)
	return connecting


## Lets the trainer go (R422), also one used before the fake: the core waits for no trainer then.
## Whether a power meter is there to ride on.
func _ride_without_trainer() -> bool:
	if _expected.has(TRAINER):
		_orqwa.disconnect_trainer()
		_expected.erase(TRAINER)
	_set_state(TRAINER, "")
	return _states[POWER_METER] in ["connected", "connecting", "reconnecting"]


## A power meter chosen takes over from the fake trainer, whose power is made up (R422).
func _choose_power_meter() -> void:
	var before: String = _expected.get(POWER_METER, "")
	_choose_device(POWER_METER, DeviceChoices.NONE, "connect_power_meter", "disconnect_power_meter")
	var now: String = _expected.get(POWER_METER, "")
	if now.is_empty() or now == before:
		return
	if _chosen(TRAINER) == FAKE_TRAINER:
		DeviceChoices.select(_trainer, NO_TRAINER)
		_choose_trainer()
	_drop_moved(POWER_METER)


## The connected device that measures what the scanned one at `index` would, being the same one
## (R422): "trainer", "power_meter" or "".
func _covered_by(index: int) -> String:
	return _orqwa.covered_by(index) if _orqwa != null and index >= 0 else ""


## A device has one role (R422): `chosen` in another, the core took it out of the one before, and
## that row has no device any more.
func _drop_moved(chosen: String) -> void:
	var kept: Array[String] = []
	for device: Dictionary in _orqwa.devices():
		kept.append(device["kind"])
	for role: String in [TRAINER, POWER_METER, CADENCE]:
		if role != chosen and _expected.has(role) and not kept.has(READING_KINDS[role]):
			_expected.erase(role)
			DeviceChoices.select(_options[role], NO_TRAINER if role == TRAINER else -1)
			_set_state(role, "")


func _choose_heart_rate() -> void:
	_choose_device(HEART_RATE, DeviceChoices.NONE, "connect_heart_rate", "disconnect_heart_rate")


func _choose_shifter() -> void:
	_choose_device(CONTROLLER, DeviceChoices.NONE, "connect_controller", "disconnect_controller")


## A device's own cadence lets go of the cadence sensor; a sensor connects at once.
func _choose_cadence() -> void:
	if _orqwa == null:
		return
	var chosen: int = _chosen(CADENCE)
	if chosen == REMEMBERED:
		_look_again(CADENCE)
	elif CADENCE_SOURCES.has(chosen):
		_orqwa.set_cadence_source(CADENCE_SOURCES[chosen])
		_expected.erase(CADENCE)
		_set_state(CADENCE, "")
	else:
		_connect_scanned(CADENCE, chosen, "connect_cadence_sensor")
		_drop_moved(CADENCE)


## Connects the scanned device chosen for `role` at once, or lets the role's device go when
## `none` is chosen (R76); `connect` and `disconnect` name the core's commands.
func _choose_device(role: String, none: int, connect: String, disconnect: String) -> void:
	if _orqwa == null:
		return
	var chosen: int = _chosen(role)
	if chosen == REMEMBERED:
		_look_again(role)
	elif chosen == none:
		if _expected.has(role):
			_orqwa.call(disconnect)
		_expected.erase(role)
		_set_state(role, "")
	else:
		_connect_scanned(role, chosen, connect)


func _connect_scanned(role: String, index: int, connect: String) -> void:
	# Part of the connected trainer or power meter: that one's readings are taken (R422).
	var by: String = _covered_by(index)
	if not by.is_empty():
		DeviceChoices.select_source(_options[role], role == CADENCE, by)
		_choose(role)
		return
	var expected: String = _names.get(index, "")
	if _keeps(role, expected):
		return
	_expected[role] = expected
	var connecting: bool = _orqwa.call(connect, index)
	_set_state(role, "connecting" if connecting else "failed")


## Whether the role already has `expected` connected or on its way: nothing to do, and the
## state stays as it is (a second connect of the same device reports nothing new).
func _keeps(role: String, expected: String) -> bool:
	return (
		_expected.get(role, "") == expected
		and _states[role] in ["connected", "connecting", "reconnecting"]
	)


## The rider chose a device used last that the scan did not show: look for it again (R69).
func _look_again(role: String) -> bool:
	_set_state(role, "connecting")
	_set_searching(true)
	_show_scan(tr("Reconnecting…"))
	return _orqwa.reconnect_devices()


func _set_state(role: String, state: String) -> void:
	_states[role] = state
	if state != "failed":
		_reasons.erase(role)
	if state != "connected":
		_readings.erase(role)
		_batteries.erase(role)
		if role == CONTROLLER:
			_shifter_status.take({})
	_render_state(role)
	if role == POWER_METER:
		_render_state(TRAINER)
	_show_found()


## Shows the role's state in the interface language and its colour: green connected, amber
## on its way, red not found or failed; beside it the device's reading or why it failed.
func _render_state(role: String) -> void:
	if role == TRAINER:
		_show_calibration()
	if role == CONTROLLER:
		_show_sketches()
	var label: Label = _state_labels[role]
	var state: String = _states[role]
	var text: String = tr(STATE_LABELS[state]) if STATE_LABELS.has(state) else ""
	if role == CONTROLLER and state == "connected" and not _shifter_status.whole():
		# Connected is not working (R407): amber, with what keeps it, while a side is silent.
		state = _shifter_status.shown_state()
		text = tr(ShifterStatus.LIMITS[_shifter_status.shown_limit()])
	if state == "failed" and _reasons.has(role):
		# The core's reasons are English; the known ones are translated, a stack's own passes.
		text += ": " + tr(_reasons[role])
	elif _states[role] == "connected" and _readings.has(role):
		text += "  " + _readings[role]
	# Where the ride's power comes from, when the trainer measures it too but the pedals count.
	if role == TRAINER and state == "connected" and _states[POWER_METER] == "connected":
		text += " · " + tr("power: power meter")
	DeviceItem.paint_state(label, state, text)
	_show_item(role)


## Whether the connected trainer is calibrated, and how the trainer is set up (R374, R403):
## the connected one, else the one ridden last.
## The setup is read again when the trainer connects or lets go, or when `again`.
func _show_calibration(again: bool = false) -> void:
	var connected: bool = _orqwa != null and _states[TRAINER] == "connected"
	_calibrate_button.disabled = not connected
	var calibration: Dictionary = _orqwa.trainer_calibration() if connected else {}
	DeviceDetails.show_calibrated(_calibrate_button, connected, not calibration.is_empty())
	if again or connected != _setup_connected:
		_setup_connected = connected
		_trainer_setup.refresh(connected)


## The chosen shifter's model, "" for none: the keyboard shifts.
func _shifter_model() -> String:
	var chosen: int = _chosen(CONTROLLER)
	var unfound: String = ShifterStatus.model_named(_selected_name(CONTROLLER))
	return "" if chosen == DeviceChoices.NONE else _shifter_models.get(chosen, unfound)


## Draws the trainer with the bike ridden's cassette, and what the chosen shifter's buttons (the
## keyboard's keys without one) and the phone remote's do on that bike, as the rider set them.
func _show_sketches() -> void:
	if _orqwa == null:
		return
	var bike: Dictionary = {}
	for entry: Dictionary in _orqwa.bikes():
		bike = entry if entry.get("active", false) else bike
	var chainrings: PackedInt32Array = bike.get("chainrings", PackedInt32Array())
	var cassette: PackedInt32Array = bike.get("cassette", PackedInt32Array())
	_sketches[TRAINER].show_trainer(cassette)
	var model: String = _shifter_model()
	var buttons: Array = [] if model.is_empty() else _orqwa.button_map(model)
	_sketches[CONTROLLER].show_buttons(model, buttons, chainrings.size())
	_sketches[CONTROLLER].show_note(_shifter_status.note(model))
	var remote: String = ButtonDialog.PHONE_REMOTE
	_sketches[REMOTE].show_buttons(remote, _orqwa.button_map(remote), chainrings.size())


## `page` with the role's sketch filling the room under its controls and state (R394); the
## trainer's beside its setup, the shifter's beside what its buttons do.
func _sketched(role: String, page: Control) -> Control:
	var sketch: DeviceSketch = DeviceSketch.new()
	if role in [POWER_METER, CADENCE, HEART_RATE]:
		sketch.show_sensor(role)
	_sketches[role] = sketch
	sketch.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var drawn: Control = sketch
	if role == TRAINER:
		drawn = HalfSplit.of(sketch, _trainer_setup)
	elif role == CONTROLLER:
		# Two columns of actions such as "Outer chainring (harder)" want more than half.
		# A pair's left buttons left of its drawing, its right ones right of it.
		drawn = HalfSplit.around(sketch, _left_mapping, _button_mapping, SHIFTER_SETTINGS_SHARE)
	page.add_child(drawn)
	return page


## The role's entry in the list: the device chosen and how it is doing; its batteries under its
## sketch.
func _show_item(role: String) -> void:
	var option: OptionButton = _options[role]
	var chosen: String = ""
	var meta: int = -1
	if option.selected >= 0:
		chosen = option.get_item_text(option.selected)
		meta = option.get_item_metadata(option.selected)
	# "None" entries are no device, except the fake trainer and the cadence's sources; a device
	# used last, shown by name until found, is one.
	var device: bool = (
		(role == TRAINER and meta != NO_TRAINER)
		or role == CADENCE
		or meta >= 0
		or meta == REMEMBERED
	)
	var batteries: Dictionary = _batteries.get(role, {})
	var state: String = _states[role]
	if state.is_empty() and _from_trainer.get(role, false):
		state = "connected"
	if role == CONTROLLER and state == "connected":
		state = _shifter_status.shown_state()
	_items[role].show_device(chosen, device, state, _state_labels[role].text)
	if _sketches.has(role):
		_sketches[role].show_batteries(batteries)


## Every device's entry in the list, as its choice and state are now.
func _show_items() -> void:
	for role: String in _options:
		_show_item(role)


## Shows the role's details: beside the list, or in the sheet over it when `open`.
func _show_details(role: String, open: bool) -> void:
	# Marked while its details stand beside the list; over it, each press opens them, the same
	# device's again too.
	for key: String in _items:
		_items[key].mark(key == role and _details.beside())
	_details.show_page(role, open)


func _fit(split: HBoxContainer) -> void:
	_details.fit(size.x, split, self)
	var beside: bool = _details.beside()
	for key: String in _items:
		_items[key].mark(beside and key == _details.shown())
	_list_column.custom_minimum_size.x = LIST_WIDTH if beside else 0.0
	_list_column.size_flags_horizontal = (Control.SIZE_FILL if beside else Control.SIZE_EXPAND_FILL)


func _caption(role: String) -> String:
	return OrqwaApp.phone_remote_name() if role == REMOTE else CAPTIONS[role]


func _options_by_role() -> Dictionary[String, OptionButton]:
	return {
		TRAINER: _trainer,
		POWER_METER: _power_meter,
		CADENCE: _cadence,
		HEART_RATE: _heart_rate,
		CONTROLLER: _shifter,
	}


## Shows the cadence source chosen before; a remembered sensor is selected once found.
func _select_cadence_source() -> void:
	if _orqwa == null:
		return
	var source: String = _orqwa.cadence_source()
	DeviceChoices.select_source(_cadence, true, source)


## The buttons can be set only with a shifter chosen (#139): the keyboard's keys are fixed.
func _show_buttons() -> void:
	var model: String = _shifter_model()
	_button_mapping.visible = not model.is_empty()
	_left_mapping.visible = model in [ButtonDialog.ZWIFT_RIDE, ButtonDialog.ZWIFT_CLICK_V2]
	if not model.is_empty():
		_button_mapping.show_shifter(model)
		_left_mapping.show_shifter(model)
	_show_sketches()


func _reset_options() -> void:
	DeviceChoices.fill(_options)
	_select_cadence_source()
	_shifter_models.clear()
	_names.clear()
	_show_buttons()
