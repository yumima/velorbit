class_name ButtonMapping
extends VBoxContainer
## What a shifter's buttons do (#139, R75, R77, R337): a row per button, a column per kind of
## press the shifter tells apart, each cell an action, applied as it is chosen. The shifter's
## page under Devices shows it beside the shifter's drawing; the phone remote's opens it in a
## [ButtonDialog].

## The rider gave a button's press another action.
signal assigned

## The narrowest a choice gets beside the shifter's drawing: its action is cut short rather than
## pushing the drawing under it.
const COMPACT_FIELD: float = 100.0
const FIELD: float = 240.0

var _orqwa: OrqwaApp
var _grid: GridContainer = GridContainer.new()
var _press_headings: Array[Label] = []
var _channel_captions: Array[Label] = []
## A heading row per half of a pair (R407): its caption, then a spacer under each press.
var _group_rows: Array[Array] = []
var _assignments: Array[OptionButton] = []
## The shifter shown, by the core's name.
var _model: String = ButtonDialog.DI2
## The side of a pair of shifters whose buttons it shows, "left" or "right", beside the pair's
## drawing with the other side's across it; empty for every button. Another shifter's buttons
## all show, whatever the side.
var _side: String = ""
var _note: Label = Label.new()


## `compact` keeps the choices narrow, for beside a drawing; else they are wide enough for any
## action's name. `side` shows only the "left" or "right" buttons of a pair of shifters.
func _init(compact: bool = false, side: String = "") -> void:
	_side = side
	add_theme_constant_override("separation", 12)
	var note: Label = _note
	note.text = tr("One action per press: shifting, view, music, workout or nothing.")
	note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	note.add_theme_color_override("font_color", UiTheme.MUTED)
	add_child(note)
	_grid.columns = 1 + ButtonDialog.PRESSES.size()
	_grid.add_theme_constant_override("h_separation", 12 if compact else 16)
	_grid.add_theme_constant_override("v_separation", 10)
	var corner: Control = Control.new()
	corner.custom_minimum_size = Vector2(0.0 if compact else RideOptions.CAPTION_WIDTH, 0)
	_grid.add_child(corner)
	for heading: String in ButtonDialog.PRESSES:
		var label: Label = Label.new()
		label.text = heading
		_press_headings.append(label)
		_grid.add_child(label)
	for channel: int in range(1, ButtonDialog.BUTTON_ROWS + 1):
		var caption: Label = Label.new()
		caption.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		_channel_captions.append(caption)
		_grid.add_child(caption)
		for press: int in range(ButtonDialog.PRESSES.size()):
			var option: OptionButton = OptionButton.new()
			option.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			option.custom_minimum_size = Vector2(COMPACT_FIELD if compact else FIELD, 0)
			if compact:
				option.size_flags_horizontal = Control.SIZE_EXPAND_FILL
				UiTheme.narrowable(option)
			option.add_item("")
			option.set_item_metadata(0, "")
			for action: String in OrqwaApp.button_actions():
				option.add_item("")
				option.set_item_metadata(option.item_count - 1, action)
			option.item_selected.connect(
				func(index: int) -> void:
					var action: String = option.get_item_metadata(index)
					if _orqwa != null:
						_orqwa.assign_button(_model, channel, press, action)
					assigned.emit()
			)
			_assignments.append(option)
			_grid.add_child(option)
	for group: int in range(2):
		var row: Array[Control] = [UiTheme.caption("")]
		for press: int in range(ButtonDialog.PRESSES.size()):
			row.append(Control.new())
		for cell: Control in row:
			_grid.add_child(cell)
		_group_rows.append(row)
	add_child(_grid)
	_label_actions()
	_layout()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa


## Shows the buttons of the shifter `model` (the core's name) with their actions as the core
## has them.
func show_shifter(model: String) -> void:
	_model = model
	_layout()
	if _orqwa == null:
		return
	var assigned_actions: Array = _orqwa.button_map(_model)
	for channel: int in range(mini(assigned_actions.size(), ButtonDialog.BUTTON_ROWS)):
		var presses: PackedStringArray = assigned_actions[channel]
		for press: int in range(mini(presses.size(), ButtonDialog.PRESSES.size())):
			var option: OptionButton = _assignments[channel * ButtonDialog.PRESSES.size() + press]
			for i: int in range(option.item_count):
				if option.get_item_metadata(i) == presses[press]:
					option.select(i)


## The shifter shown, by the core's name.
func model() -> String:
	return _model


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_label_actions()
		_layout()


## Shows the rows and columns of the shifter's buttons and presses, captioned for it.
func _layout() -> void:
	var captions: Array[String] = _captions()
	var presses: int = ButtonDialog.PRESSES.size()
	if _model in [ButtonDialog.ZWIFT_CLICK, ButtonDialog.ZWIFT_CLICK_V2, ButtonDialog.ZWIFT_RIDE]:
		presses = ButtonDialog.CLICK_PRESSES
	elif _model == ButtonDialog.PHONE_REMOTE:
		# A press on the page acts when the finger lands: there is no hold to wait for.
		presses = 1
	_grid.columns = 1 + presses
	for press: int in range(ButtonDialog.PRESSES.size()):
		_press_headings[press].text = tr(ButtonDialog.PRESSES[press])
		_press_headings[press].visible = press < presses
	var shown: Array[int] = _order_rows(captions)
	# Two sides of a pair stand either side of its drawing: the note would say itself twice.
	_note.visible = _groups().size() != 1
	for channel: int in range(ButtonDialog.BUTTON_ROWS):
		_channel_captions[channel].visible = channel in shown
		for press: int in range(ButtonDialog.PRESSES.size()):
			var option: OptionButton = _assignments[channel * ButtonDialog.PRESSES.size() + press]
			option.visible = channel in shown and press < presses
			# The remote's page ends the ride from its header, held: never on one tap.
			for i: int in range(option.item_count):
				var action: String = option.get_item_metadata(i)
				option.set_item_disabled(
					i, _model == ButtonDialog.PHONE_REMOTE and action == "finish_ride"
				)


## The halves of a pair whose buttons show, each with its heading and rows: both, or the one
## of this mapping's side; none for a shifter in one piece.
func _groups() -> Array[Dictionary]:
	var groups: Array[Dictionary] = []
	if _model == ButtonDialog.ZWIFT_RIDE:
		groups = ButtonDialog.RIDE_GROUPS
	elif _model == ButtonDialog.ZWIFT_CLICK_V2:
		groups = ButtonDialog.CLICK_V2_GROUPS
	if groups.is_empty() or _side.is_empty():
		return groups
	# The right half comes first in both.
	return [groups[0 if _side == "right" else 1]]


## Puts the rows in the order shown and names them: a pair's buttons grouped under the half
## they are on (R407), any other shifter's in the core's order. Returns the buttons shown,
## counted from 0.
func _order_rows(captions: Array[String]) -> Array[int]:
	var groups: Array[Dictionary] = _groups()
	var shown: Array[int] = []
	var cells: int = 1 + ButtonDialog.PRESSES.size()
	# After the corner and the presses' headings.
	var at: int = cells
	for group: int in range(_group_rows.size()):
		var used: bool = group < groups.size()
		# A heading's row is as many cells as the grid has columns now: one more would push
		# every row after it a cell along.
		for cell: int in range(_group_rows[group].size()):
			var filler: Control = _group_rows[group][cell]
			filler.visible = used and cell < _grid.columns
		if used:
			var heading: Label = _group_rows[group][0]
			heading.text = groups[group]["heading"]
			at = _place_row(_group_rows[group], at)
			for row: Array in groups[group]["rows"]:
				var channel: int = row[0]
				var name: String = row[1]
				_channel_captions[channel].text = tr(name)
				at = _place_row(_channel_row(channel), at)
				shown.append(channel)
	if groups.is_empty():
		for channel: int in range(captions.size()):
			_channel_captions[channel].text = captions[channel]
			at = _place_row(_channel_row(channel), at)
			shown.append(channel)
	return shown


## The caption and choices of the button `channel`, counted from 0.
func _channel_row(channel: int) -> Array[Control]:
	var row: Array[Control] = [_channel_captions[channel]]
	for press: int in range(ButtonDialog.PRESSES.size()):
		row.append(_assignments[channel * ButtonDialog.PRESSES.size() + press])
	return row


## Moves `row`'s cells to the grid's place `at`; where the next row goes.
func _place_row(row: Array[Control], at: int) -> int:
	for cell: Control in row:
		_grid.move_child(cell, at)
		at += 1
	return at


## What the shifter's buttons are called, in the core's numbering.
func _captions() -> Array[String]:
	var captions: Array[String] = []
	var named: Array[String] = []
	if _model == ButtonDialog.ZWIFT_CLICK_V2:
		named = ButtonDialog.CLICK_V2_BUTTONS
	elif _model == ButtonDialog.ZWIFT_RIDE:
		named = ButtonDialog.RIDE_BUTTONS
	elif _model == ButtonDialog.ZWIFT_CLICK:
		named = ButtonDialog.CLICK_BUTTONS
	elif _model == ButtonDialog.PHONE_REMOTE:
		named = ButtonDialog.PHONE_BUTTONS
	for caption: String in named:
		captions.append(tr(caption))
	if named.is_empty():
		for channel: int in range(1, ButtonDialog.CHANNELS + 1):
			captions.append(tr("D-Fly channel %d") % channel)
	return captions


## Names the actions in the interface language.
func _label_actions() -> void:
	for option: OptionButton in _assignments:
		for i: int in range(option.item_count):
			var action: String = option.get_item_metadata(i)
			var label: String = ButtonDialog.ACTION_LABELS.get(action, action)
			option.set_item_text(i, tr(label) if action else tr("Nothing"))
