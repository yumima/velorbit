class_name FoundDevices
extends GridContainer
## The other devices a scan found, one a line (R342, R392): what kind of device it is, its name,
## how well it is heard and a button to connect it. The devices in use and how they are doing
## show in their rows above, never again here. The Devices tab fills it and does what it asks.

## The rider wants the scanned device `index` connected as the role's device.
signal connect_wanted(role: String, index: int)
## Signal strengths, in dBm, from which a device is heard well, or at all reliably.
const STRONG_DBM: int = -60
const GOOD_DBM: int = -75


func _init() -> void:
	columns = 4
	size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	add_theme_constant_override("h_separation", 20)
	add_theme_constant_override("v_separation", 8)


## Lists of the scan's `found` devices those not in use. `kinds` has a Dictionary for each role,
## in the order listed: `role`, `device` (the core's kind), `kind` (translated) and `held`, the
## name of the role's own device. A device whose readings the one in use gives already, being the
## same (R422), is left out: `covered_by` tells of a scan index which that is, "" for none.
func show_found(found: Array, kinds: Array[Dictionary], covered_by: Callable) -> void:
	var entries: Array[Dictionary] = []
	for kind: Dictionary in kinds:
		var held: String = kind["held"]
		for device: Dictionary in found:
			if device["kind"] != kind["device"] or device["name"] == held:
				continue
			var covering: String = covered_by.call(device["index"])
			if not covering.is_empty():
				continue
			var entry: Dictionary = kind.duplicate()
			entry.merge({"name": device["name"], "rssi": device["rssi"], "index": device["index"]})
			entry["switch"] = not held.is_empty()
			entries.append(entry)
	show_devices(entries)


## Lists `entries`, each a Dictionary: `role`, `kind` (translated), `name`, `rssi` (dBm, or null
## for none heard), `index` (the scan's) and `switch`: true when the row has a device of its own.
func show_devices(entries: Array[Dictionary]) -> void:
	for cell: Node in get_children():
		remove_child(cell)
		cell.queue_free()
	for entry: Dictionary in entries:
		_add_line(entry)
	visible = not entries.is_empty()


func _add_line(entry: Dictionary) -> void:
	var role: String = entry["role"]
	var kind_text: String = entry["kind"]
	var name_text: String = entry["name"]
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
	var button: Button = Button.new()
	button.custom_minimum_size = Vector2(120, 36)
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	# With a device of the kind in the row, one click switches to this one.
	var switch: bool = entry.get("switch", false)
	button.text = tr("Use instead") if switch else tr("Connect")
	if role == DevicesTab.POWER_METER:
		button.tooltip_text = tr("Replaces trainer power and cadence")
	elif switch:
		button.tooltip_text = tr("Replaces the connected device")
	var index: int = entry["index"]
	button.pressed.connect(func() -> void: connect_wanted.emit(role, index))
	for cell: Control in [kind, device_name, heard, button]:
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
