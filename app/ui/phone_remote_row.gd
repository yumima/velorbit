class_name PhoneRemoteRow
extends Node
## The phone remote's row under Devices (#228): on or off, what its buttons do behind its pen,
## its code behind the button beside it, and how it is doing; its last attempt to start may
## have failed. Its cells sit in the devices' columns.

## The rider wants to give the phone's buttons something to do.
signal buttons_wanted

var _orqwa: OrqwaApp
var _switch: CheckButton = CheckButton.new()
var _pen: Button = Button.new()
var _code: Button = Button.new()
var _state: Label = Label.new()
var _dialog: RemoteDialog = RemoteDialog.new()
var _failed: bool = false


func _init() -> void:
	_switch.toggled.connect(_on_toggled)
	# The rider's buttons, set up whether the remote is on or not.
	_pen.icon = UiIcons.texture("pencil")
	_pen.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_pen.custom_minimum_size = Vector2(44, 0)
	_pen.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_pen.pressed.connect(buttons_wanted.emit)
	_code.icon = UiIcons.texture("qr")
	_code.custom_minimum_size = Vector2(110, 0)
	_code.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_code.disabled = true
	_code.pressed.connect(_dialog.open)
	_state.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_state.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_label()


## Puts the row's cells into `grid`, after its caption, and its dialog under the grid too: a
## window takes its theme from the Control it hangs from, which this row is not.
func add_cells(grid: GridContainer) -> void:
	var caption: Label = Label.new()
	# The core's name, translated as the label shows it.
	caption.text = OrqwaApp.phone_remote_name()
	caption.custom_minimum_size = Vector2(RideOptions.CAPTION_WIDTH, 0)
	DevicesTab.beside(caption, _switch)
	grid.add_child(caption)
	# How it is doing under the switch, as a device's under its name.
	var remote: VBoxContainer = VBoxContainer.new()
	remote.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	remote.add_child(_switch)
	remote.add_child(_state)
	grid.add_child(remote)
	for cell: Control in [_pen, _code]:
		grid.add_child(cell)
	grid.add_child(_dialog)


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	# Texts first: a phone may load the page the moment the remote is back on.
	_dialog.bind(orqwa)
	_failed = not _orqwa.resume_phone_remote()
	refresh()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_label()
		refresh()


func _label() -> void:
	_switch.text = tr("Shift from a phone or tablet")
	_switch.tooltip_text = tr("A phone or tablet on the same Wi-Fi shifts and controls the ride")
	_pen.tooltip_text = tr("What the buttons do")
	_code.text = tr("Code")
	_code.tooltip_text = tr("Code and address for the phone or tablet")


## Turns the phone remote on, showing its code to scan at once, or off. Should its port be
## taken, it stays off and the row says it failed; the notice says why.
func _on_toggled(on: bool) -> void:
	_failed = not _orqwa.set_phone_remote(on)
	refresh()
	if on and not _failed:
		_dialog.open()


## Shows how the phone remote is doing: off, waiting for a phone, connected, or failed.
func refresh() -> void:
	var remote: Dictionary = _orqwa.phone_remote() if _orqwa != null else {}
	var on: bool = remote.get("on", false)
	_switch.set_pressed_no_signal(on)
	_code.disabled = not on
	var state: String = ""
	if _failed and not on:
		state = "failed"
	elif on:
		state = "connected" if remote.get("connected", false) else "waiting"
	var label: String = DevicesTab.STATE_LABELS.get(state, "")
	DevicesTab.paint_state(_state, state, tr(label) if not label.is_empty() else "")
	if _dialog.visible:
		_dialog.refresh()
