class_name FoundDevices
extends GridContainer
## What a scan found and what is connected, one device a line (R342): what kind of device it
## is, its name, how well it is heard, how it is doing, and a button to connect it or let it
## go. The Devices tab fills it and does what the buttons ask.

## The rider wants the scanned device `index` connected as the role's device.
signal connect_wanted(role: String, index: int)
## The rider wants the role's device let go.
signal disconnect_wanted(role: String)
## The rider wants a device that did not connect tried again.
signal retry_wanted

## States in which a device is the role's, or on its way to being it.
const HELD: Array[String] = ["connected", "connecting", "reconnecting"]
## Signal strengths, in dBm, from which a device is heard well, or at all reliably.
const STRONG_DBM: int = -60
const GOOD_DBM: int = -75


func _init() -> void:
	columns = 5
	size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	add_theme_constant_override("h_separation", 20)
	add_theme_constant_override("v_separation", 8)


## Lists `entries`, each a Dictionary: `role`, `kind` (translated), `name`, `rssi` (dBm, or null
## for none heard), `index` (the scan's, or −1 for a device connected but not in the scan) and
## `state` (as the Devices tab's rows have it, with its `label` already in the interface
## language), and `switch`: true when another device of the kind is in use.
func show_devices(entries: Array[Dictionary]) -> void:
	for cell: Node in get_children():
		remove_child(cell)
		cell.queue_free()
	for entry: Dictionary in entries:
		_add_line(entry)
	visible = not entries.is_empty()


func _add_line(entry: Dictionary) -> void:
	var role: String = entry["role"]
	var state: String = entry["state"]
	var kind_text: String = entry["kind"]
	var name_text: String = entry["name"]
	var state_text: String = entry.get("label", "")
	var kind: Label = _cell(kind_text, UiTheme.MUTED)
	var device_name: Label = _cell(name_text, UiTheme.TEXT)
	# Long names are cut rather than widening the page past a small window (R94).
	device_name.clip_text = true
	device_name.custom_minimum_size = Vector2(220, 0)
	var rssi: Variant = entry["rssi"]
	var heard: Label = _cell(signal_text(rssi), UiTheme.MUTED)
	if rssi != null:
		heard.tooltip_text = "%d dBm" % rssi
		heard.mouse_filter = Control.MOUSE_FILTER_PASS
	var doing: Label = _cell(state_text, UiTheme.MUTED)
	DevicesTab.paint_state(doing, state, doing.text)
	var button: Button = Button.new()
	button.custom_minimum_size = Vector2(120, 36)
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	if state in HELD:
		button.text = tr("Disconnect")
		button.pressed.connect(func() -> void: disconnect_wanted.emit(role))
	elif state in ["missing", "failed"]:
		# Asleep, out of reach or busy with another app: wake it and try again.
		button.text = tr("Try again")
		button.pressed.connect(func() -> void: retry_wanted.emit())
	else:
		# Another device of the kind connected: one click switches to this one.
		var switch: bool = entry.get("switch", false)
		button.text = tr("Use instead") if switch else tr("Connect")
		if role == DevicesTab.POWER_METER:
			button.tooltip_text = tr("Its power and cadence count instead of the trainer's")
		elif switch:
			button.tooltip_text = tr("Disconnects the one in use and connects this one")
		var index: int = entry["index"]
		button.disabled = index < 0
		button.pressed.connect(func() -> void: connect_wanted.emit(role, index))
	for cell: Control in [kind, device_name, heard, doing, button]:
		add_child(cell)


## How well a device is heard, in words: a signal in dBm means little to most riders.
func signal_text(rssi: Variant) -> String:
	if rssi == null:
		return ""
	var dbm: int = rssi
	if dbm >= STRONG_DBM:
		return tr("Strong signal")
	if dbm >= GOOD_DBM:
		return tr("Good signal")
	return tr("Weak signal")


## A line's cell; device names are never translated, and the other texts come translated.
static func _cell(text: String, color: Color) -> Label:
	var label: Label = Label.new()
	label.text = text
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	label.add_theme_color_override("font_color", color)
	return label
