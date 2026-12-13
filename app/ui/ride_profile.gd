class_name RideProfile
extends VBoxContainer
## The ride settings' Profile tab (R98): the bike ridden and how the rider sits on it (R376),
## the rider's figures, drivetrain and zones, changed during the ride as before it. The trainer
## difficulty rides start with is left out; the Ride tab has the ride's own.

## The rider changed their profile: all of it, shaped like `OrqwaApp.profile()`.
signal changed(profile: Dictionary)

var _profile: Dictionary = {}
var _orqwa: OrqwaApp
var _bike: OptionButton = OptionButton.new()
var _position: OptionButton = OptionButton.new()
var _bike_rows: GridContainer = GridContainer.new()
## The bikes `_bike` lists, as `OrqwaApp.bikes()` gives them.
var _bikes: Array = []
## The positions `_position` lists, by name.
var _positions: PackedStringArray = []
var _form: ProfileForm = ProfileForm.new()
var _zones: ZonesEditor = ZonesEditor.new()


func _init() -> void:
	add_theme_constant_override("separation", 24)
	_bike_rows.columns = 2
	_bike_rows.add_theme_constant_override("h_separation", 24)
	_bike_rows.add_theme_constant_override("v_separation", 12)
	# Bikes are named by their riders: never translated.
	_bike.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	for row: Array in [[tr("Bike"), _bike], [tr("Riding position"), _position]]:
		var caption: Label = Label.new()
		caption.text = row[0]
		var field: Control = row[1]
		field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_bike_rows.add_child(caption)
		_bike_rows.add_child(field)
	_bike_rows.hide()
	add_child(_bike_rows)
	_bike.item_selected.connect(_on_bike_selected)
	_position.item_selected.connect(_on_position_selected)
	_form.hide_default_difficulty()
	add_child(_form)
	add_child(_zones)
	_form.changed.connect(_on_changed)
	_zones.changed.connect(_on_changed)


## Offers the rider's bikes from `orqwa`; changes to them reach the ride at once.
func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_show_bikes()


## Shows the rider's `profile` (`OrqwaApp.profile()`) without emitting `changed`.
func edit(profile: Dictionary) -> void:
	_show_bikes()
	_profile = profile.duplicate()
	_form.edit(profile)
	var power: PackedFloat64Array = profile.get("power_zones_pct", ZonesEditor.DEFAULT_POWER)
	var heart: PackedFloat64Array = profile.get("heart_rate_zones_pct", ZonesEditor.DEFAULT_HEART)
	_zones.edit(power, heart, _form.ftp(), _form.max_heart_rate())


func _on_changed() -> void:
	_zones.set_bases(_form.ftp(), _form.max_heart_rate())
	_profile.merge(_form.profile(), true)
	_profile["power_zones_pct"] = _zones.power_pct()
	_profile["heart_rate_zones_pct"] = _zones.heart_pct()
	changed.emit(_profile.duplicate())


func _show_bikes() -> void:
	_bike_rows.visible = _orqwa != null
	if _orqwa == null:
		return
	_bikes = _orqwa.bikes()
	_bike.clear()
	for i: int in range(_bikes.size()):
		var bike: Dictionary = _bikes[i]
		var bike_name: String = bike.get("name", "")
		_bike.add_item(bike_name)
		var active: bool = bike.get("active", false)
		if active:
			_bike.select(i)
	_show_positions()


## The positions the bike ridden offers, its own selected.
func _show_positions() -> void:
	var bike: Dictionary = _ridden()
	var kind: String = bike.get("kind", "road")
	_positions = PackedStringArray()
	var kinds: Array = _orqwa.bike_choices().get("kinds", [])
	for entry: Dictionary in kinds:
		if entry.get("name", "") == kind:
			_positions = entry.get("positions", PackedStringArray())
	_position.clear()
	for position: String in _positions:
		var label: String = (
			BikeDialog.UPRIGHT
			if _positions.size() == 1
			else BikeDialog.POSITIONS.get(position, position)
		)
		_position.add_item(tr(label))
	var chosen: String = bike.get("position", "")
	_position.select(maxi(_positions.find(chosen), 0))
	_position.disabled = _positions.size() < 2


func _ridden() -> Dictionary:
	var index: int = _bike.selected
	if index < 0 or index >= _bikes.size():
		return {}
	var bike: Dictionary = _bikes[index]
	return bike


func _on_bike_selected(_index: int) -> void:
	var id: String = _ridden().get("id", "")
	_orqwa.use_bike(id)
	_show_bikes()


func _on_position_selected(index: int) -> void:
	var bike: Dictionary = _ridden().duplicate()
	if bike.is_empty() or index < 0 or index >= _positions.size():
		return
	bike["position"] = _positions[index]
	var id: String = bike.get("id", "")
	_orqwa.save_bike(id, bike)
	_show_bikes()
