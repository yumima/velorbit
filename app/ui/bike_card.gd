class_name BikeCard
extends PanelContainer
## The bike the trainer simulates, under Devices (R379): drawn with its name and gearing, what
## the shifter's paddles do on it (R381), and its form, asked for once a trainer and a shifter
## connect while the rider still rides the bike made for them.

## The rider saved their bike here: its weight and gears change course times and the Profile
## tab's bikes.
signal bike_changed

var _orqwa: OrqwaApp
var _drawing: BikeDrawing = BikeDrawing.new()
var _name: Label = Label.new()
var _gearing: Label = Label.new()
var _hint: Label = Label.new()
var _edit: Button = Button.new()
## What the shifter's paddles do on this bike: which buttons shift what depends on both.
var _shifter_drawing: ShifterDrawing = ShifterDrawing.new()
var _dialog: BikeDialog = BikeDialog.new()
## The shifter drawn: the core's model name, "" for none (the keyboard).
var _shifter_model: String = ""
## The rider has been asked for their bike since they were chosen; once is enough.
var _asked: bool = false


func _init() -> void:
	add_theme_stylebox_override("panel", UiTheme.panel())
	hide()
	var row: HBoxContainer = HBoxContainer.new()
	row.add_theme_constant_override("separation", 16)
	_drawing.custom_minimum_size = Vector2(150, 90)
	row.add_child(_drawing)
	var text: VBoxContainer = VBoxContainer.new()
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_name.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_name.add_theme_font_size_override("font_size", 18)
	text.add_child(_name)
	_gearing.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_gearing.add_theme_color_override("font_color", UiTheme.MUTED)
	text.add_child(_gearing)
	_hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_hint.add_theme_color_override("font_color", UiTheme.MUTED)
	text.add_child(_hint)
	row.add_child(text)
	_edit.tooltip_text = tr("Its weight, tires and gears are what the trainer simulates")
	_edit.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_edit.pressed.connect(set_up_bike)
	row.add_child(_edit)
	var column: VBoxContainer = VBoxContainer.new()
	column.add_theme_constant_override("separation", 12)
	column.add_child(row)
	column.add_child(_shifter_drawing)
	add_child(column)
	add_child(_dialog)
	_dialog.bike_confirmed.connect(_on_confirmed)


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa


## Shows the bike ridden while a trainer is connected, and asks for the rider's own bike the
## first time a trainer and a shifter are both connected and the card is on screen.
func show_bike(trainer: bool, shifter: bool) -> void:
	visible = trainer and _orqwa != null
	if not visible:
		return
	var bike: Dictionary = active_bike()
	_drawing.bike = bike
	_name.text = bike.get("name", "")
	var chainrings: PackedInt32Array = bike.get("chainrings", PackedInt32Array())
	var cassette: PackedInt32Array = bike.get("cassette", PackedInt32Array())
	_gearing.text = BikeDialog.gearing_text(chainrings, cassette)
	var set_up: bool = _orqwa.bikes_set_up()
	_edit.text = tr("Edit bike…") if set_up else tr("Set up bike…")
	_hint.text = "" if set_up else tr("Not set up yet: tell Velorbit your bike and its gears.")
	_hint.visible = not set_up
	show_shifter(_shifter_model)
	if not set_up and shifter and not _asked and is_visible_in_tree():
		_asked = true
		set_up_bike.call_deferred()


## Draws what the paddles of the shifter `model` ("" for none: the keyboard's keys) do on the
## bike ridden, as the rider assigned them.
func show_shifter(model: String) -> void:
	_shifter_model = model
	if _orqwa == null or not visible:
		return
	var chainrings: PackedInt32Array = active_bike().get("chainrings", PackedInt32Array())
	var buttons: Array = [] if model.is_empty() else _orqwa.button_map(model)
	_shifter_drawing.show_shifter(model, buttons, chainrings.size())


## Another rider is asked for their bike again.
func forget_asked() -> void:
	_asked = false


## A ride starting hides the tab, but not a window it opened.
func close_dialog() -> void:
	_dialog.hide()


func active_bike() -> Dictionary:
	for entry: Dictionary in _orqwa.bikes():
		if entry.get("active", false):
			return entry
	return {}


func set_up_bike() -> void:
	var units: String = _orqwa.profile().get("units", "metric")
	_dialog.edit(active_bike(), _orqwa.bike_choices(), units == "imperial")
	if not _orqwa.bikes_set_up():
		_dialog.title = tr("Your bike")


## The bike ridden changes the gears at once, a ride under way's too (R376); whoever shows the
## card redraws it, as the devices are now.
func _on_confirmed(id: String, bike: Dictionary) -> void:
	_orqwa.save_bike(id, bike)
	bike_changed.emit()
