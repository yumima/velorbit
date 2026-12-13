class_name BikeDialog
extends ConfirmationDialog
## One of the rider's bikes (R376): name, make, type, colour, weight, tyres, how the rider sits
## on it, its gearing and cranks, with a drawing of it that follows each change. Under each of
## chainrings, cassette and cranks a field always shows the teeth or length chosen: the rider
## writes their own there, and the list above follows, at "Custom…" when it has no such part
## (R384). Saving is left to the caller.

## The bike as `OrqwaApp.bikes()` lists them; `id` is empty for a new bike.
signal bike_confirmed(id: String, bike: Dictionary)

# i18n-begin
const KINDS: Dictionary[String, String] = {
	"road": "Road",
	"aero": "Aero road",
	"time_trial": "Time trial",
	"gravel": "Gravel",
	"cyclocross": "Cyclocross",
	"mountain": "Mountain",
	"hybrid": "Hybrid",
}
const SHIFTING: Dictionary[String, String] = {
	"synchronized": "Synchronized: the right shifter alone, the front follows",
	"compensating": "Compensating: you shift the front, the rear follows",
	"manual": "By hand: front and rear each on their own",
}
const POSITIONS: Dictionary[String, String] = {
	"tops": "Upright, hands on the tops",
	"hoods": "Hands on the hoods",
	"drops": "Hands in the drops",
	"aero": "Aero bars",
}
## On a flat bar the rider can only sit upright: worded for it.
const UPRIGHT: String = "Upright"
# i18n-end
const KG_PER_LB: float = 0.45359237

var _id: String = ""
var _choices: Dictionary = {}
var _imperial: bool = false
var _drawing: BikeDrawing = BikeDrawing.new()
var _name: LineEdit = LineEdit.new()
var _brand: OptionButton = OptionButton.new()
var _own_brand: LineEdit = LineEdit.new()
var _kind: OptionButton = OptionButton.new()
var _colour: ColorPickerButton = ColorPickerButton.new()
var _mass: SpinBox = SpinBox.new()
var _tyre: OptionButton = OptionButton.new()
var _circumference: SpinBox = SpinBox.new()
var _position: OptionButton = OptionButton.new()
var _chainrings: OptionButton = OptionButton.new()
var _own_chainrings: LineEdit = LineEdit.new()
var _cassette: OptionButton = OptionButton.new()
var _own_cassette: LineEdit = LineEdit.new()
var _crank: OptionButton = OptionButton.new()
var _own_crank: SpinBox = SpinBox.new()
var _shifting: OptionButton = OptionButton.new()
var _form_scroll: ScrollContainer = ScrollContainer.new()
var _gears: Label = Label.new()
## The positions `_position` lists, by name, for the kind chosen.
var _positions: PackedStringArray = []


func _ready() -> void:
	theme = UiTheme.build()
	ok_button_text = tr("Save")
	min_size = Vector2i(760, 560)
	var page: HBoxContainer = HBoxContainer.new()
	page.add_theme_constant_override("separation", 24)
	var left: VBoxContainer = VBoxContainer.new()
	left.add_theme_constant_override("separation", 12)
	_drawing.custom_minimum_size = Vector2(320, 200)
	var frame: PanelContainer = PanelContainer.new()
	frame.add_theme_stylebox_override("panel", UiTheme.panel())
	frame.add_child(_drawing)
	left.add_child(frame)
	_gears.add_theme_color_override("font_color", UiTheme.MUTED)
	_gears.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_gears.custom_minimum_size = Vector2(320, 0)
	left.add_child(_gears)
	page.add_child(left)

	var form: GridContainer = GridContainer.new()
	form.columns = 2
	form.add_theme_constant_override("h_separation", 16)
	form.add_theme_constant_override("v_separation", 10)
	form.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_name.placeholder_text = tr("My bike")
	_own_brand.placeholder_text = tr("Make")
	_own_chainrings.placeholder_text = tr("e.g. 50/34")
	_own_cassette.placeholder_text = tr("e.g. 11-12-13-14-15-17-19-21-24-28")
	_mass.step = 0.1
	_circumference.step = 1.0
	_circumference.suffix = " mm"
	_own_crank.step = 0.5
	_own_crank.suffix = " mm"
	_shifting.tooltip_text = tr(
		"As electronic groupsets shift: the rear moves two cogs when the front shifts"
	)
	_colour.edit_alpha = false
	_colour.custom_minimum_size = Vector2(0, 32)
	# i18n-begin
	for row: Array in [
		["Name", _name],
		["Make", _brand],
		["", _own_brand],
		["Type", _kind],
		["Color", _colour],
		["Weight", _mass],
		["Tires", _tyre],
		["", _circumference],
		["Riding position", _position],
		["Chainrings", _chainrings],
		["Teeth", _own_chainrings],
		["Cassette", _cassette],
		["Teeth", _own_cassette],
		["Cranks", _crank],
		["Length", _own_crank],
		["Front shifting", _shifting],
	]:
		# i18n-end
		var caption: Label = Label.new()
		var text: String = row[0]
		caption.text = tr(text) if not text.is_empty() else ""
		var field: Control = row[1]
		field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		form.add_child(caption)
		form.add_child(field)
		# A make or wheel of the rider's own shows with its row only when "Other…" is chosen
		# above it. The teeth and the crank length show always: hiding them left riders
		# with a list that said "Other…" and nowhere to write.
		if text.is_empty():
			field.visibility_changed.connect(
				func() -> void: caption.visible = field.visible, CONNECT_DEFERRED
			)
	# On a short screen the form scrolls rather than pushing a row out of sight.
	_form_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_form_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_form_scroll.custom_minimum_size = Vector2(380, 0)
	_form_scroll.add_child(form)
	page.add_child(_form_scroll)
	add_child(page)

	_name.text_changed.connect(func(_text: String) -> void: _redraw())
	_brand.item_selected.connect(func(_index: int) -> void: _show_own_fields())
	_own_brand.text_changed.connect(func(_text: String) -> void: _redraw())
	_kind.item_selected.connect(func(_index: int) -> void: _on_kind_selected())
	_colour.color_changed.connect(func(_picked: Color) -> void: _redraw())
	_mass.value_changed.connect(func(_value: float) -> void: _redraw())
	_tyre.item_selected.connect(func(_index: int) -> void: _show_own_fields())
	_circumference.value_changed.connect(func(_value: float) -> void: _redraw())
	_position.item_selected.connect(func(_index: int) -> void: _redraw())
	_chainrings.item_selected.connect(
		func(index: int) -> void:
			_on_teeth_chosen(_chainrings, _own_chainrings, "chainrings", index)
	)
	_own_chainrings.text_changed.connect(
		func(_text: String) -> void: _on_teeth_written(_chainrings, _own_chainrings, "chainrings")
	)
	_cassette.item_selected.connect(
		func(index: int) -> void: _on_teeth_chosen(_cassette, _own_cassette, "cassettes", index)
	)
	_own_cassette.text_changed.connect(
		func(_text: String) -> void: _on_teeth_written(_cassette, _own_cassette, "cassettes")
	)
	_crank.item_selected.connect(func(index: int) -> void: _on_crank_chosen(index))
	_own_crank.value_changed.connect(func(_value: float) -> void: _on_crank_written())
	_shifting.item_selected.connect(func(_index: int) -> void: _redraw())
	confirmed.connect(
		func() -> void:
			var confirmed_bike: Dictionary = bike()
			# The rider set this bike up in its form (R379).
			confirmed_bike["confirmed"] = true
			bike_confirmed.emit(_id, confirmed_bike)
	)


## Opens the dialog for `bike` (as `OrqwaApp.bikes()` lists them; a new bike if it has no
## id), offering `choices` (`OrqwaApp.bike_choices()`), its weight in pounds if `imperial`.
func edit(given: Dictionary, choices: Dictionary, imperial: bool) -> void:
	_choices = choices
	_imperial = imperial
	_id = given.get("id", "")
	title = tr("New bike") if _id.is_empty() else tr("Edit bike")
	_fill_lists()
	_name.text = given.get("name", "")
	var brand: String = given.get("brand", "")
	var brands: PackedStringArray = _choices.get("brands", PackedStringArray())
	_brand.select(0)
	_own_brand.text = ""
	if brands.has(brand):
		_brand.select(brands.find(brand) + 1)
	elif not brand.is_empty():
		_brand.select(_brand.item_count - 1)
		_own_brand.text = brand
	var kinds: Array = _choices.get("kinds", [])
	var kind: String = given.get("kind", "road")
	for i: int in range(kinds.size()):
		var entry: Dictionary = kinds[i]
		if entry.get("name", "") == kind:
			_kind.select(i)
	_colour.color = given.get("colour", Color(0.17, 0.42, 0.69))
	var bounds: PackedFloat64Array = _choices.get("mass_kg", PackedFloat64Array([3.0, 40.0]))
	var factor: float = 1.0 / KG_PER_LB if imperial else 1.0
	_mass.min_value = bounds[0] * factor
	_mass.max_value = bounds[1] * factor
	_mass.suffix = " lb" if imperial else " kg"
	var mass: float = given.get("mass_kg", 8.0)
	_mass.set_value_no_signal(mass * factor)
	var wheel: PackedFloat64Array = _choices.get(
		"wheel_circumference_m", PackedFloat64Array([1.2, 2.5])
	)
	_circumference.min_value = wheel[0] * 1000.0
	_circumference.max_value = wheel[1] * 1000.0
	var circumference: float = given.get("wheel_circumference_m", 2.105)
	_circumference.set_value_no_signal(roundf(circumference * 1000.0))
	_tyre.select(_tyre.item_count - 1)
	var tyres: Array = _choices.get("tyres", [])
	for i: int in range(tyres.size()):
		var tyre: Dictionary = tyres[i]
		var tyre_circumference: float = tyre.get("circumference_m", 0.0)
		if absf(tyre_circumference - circumference) < 0.0005:
			_tyre.select(i)
	var ring_presets: Array = _choices.get("chainrings", [])
	var rings: PackedInt32Array = given.get("chainrings", PackedInt32Array())
	_select_teeth(_chainrings, _own_chainrings, ring_presets, rings, "/")
	var cassette_presets: Array = _choices.get("cassettes", [])
	var cogs: PackedInt32Array = given.get("cassette", PackedInt32Array())
	_select_teeth(_cassette, _own_cassette, cassette_presets, cogs, "-")
	var cranks: PackedFloat64Array = _choices.get(
		"crank_lengths_m", PackedFloat64Array([0.170, 0.1725, 0.175])
	)
	var crank_bounds: PackedFloat64Array = _choices.get(
		"crank_length_m", PackedFloat64Array([0.110, 0.200])
	)
	_own_crank.min_value = crank_bounds[0] * 1000.0
	_own_crank.max_value = crank_bounds[1] * 1000.0
	var crank_length: float = given.get("crank_length_m", 0.1725)
	_own_crank.set_value_no_signal(crank_length * 1000.0)
	_match_crank()
	var shifting: String = given.get("shifting", "synchronized")
	_shifting.select(maxi(SHIFTING.keys().find(shifting), 0))
	var position: String = given.get("position", "")
	_show_positions(position)
	_show_own_fields()
	popup_centered()


## The bike as the form has it, shaped like `OrqwaApp.bikes()` lists them.
func bike() -> Dictionary:
	var kinds: Array = _choices.get("kinds", [])
	var kind: Dictionary = (
		kinds[_kind.selected] if _kind.selected >= 0 and _kind.selected < kinds.size() else {}
	)
	var brands: PackedStringArray = _choices.get("brands", PackedStringArray())
	var brand: String = ""
	if _brand.selected == _brand.item_count - 1:
		brand = _own_brand.text.strip_edges()
	elif _brand.selected > 0 and _brand.selected <= brands.size():
		brand = brands[_brand.selected - 1]
	var tyres: Array = _choices.get("tyres", [])
	var circumference: float = _circumference.value / 1000.0
	if _tyre.selected >= 0 and _tyre.selected < tyres.size():
		var tyre: Dictionary = tyres[_tyre.selected]
		circumference = tyre.get("circumference_m", circumference)
	var position: String = (
		_positions[_position.selected]
		if _position.selected >= 0 and _position.selected < _positions.size()
		else ""
	)
	return {
		"id": _id,
		"name": _name.text.strip_edges(),
		"brand": brand,
		"kind": kind.get("name", "road"),
		"colour": _colour.color,
		"mass_kg": _mass.value * (KG_PER_LB if _imperial else 1.0),
		"wheel_circumference_m": circumference,
		"position": position,
		"chainrings": _written_teeth(_own_chainrings),
		"cassette": _written_teeth(_own_cassette),
		"crank_length_m": _own_crank.value / 1000.0,
		"shifting": SHIFTING.keys()[maxi(_shifting.selected, 0)],
	}


## The gearing in words: how many gears, the easiest and the hardest, as the bike has them.
static func gearing_text(chainrings: PackedInt32Array, cassette: PackedInt32Array) -> String:
	if chainrings.is_empty() or cassette.is_empty():
		return TranslationServer.translate("Choose chainrings and a cassette.")
	var rings: PackedInt32Array = chainrings.duplicate()
	rings.sort()
	var cogs: PackedInt32Array = cassette.duplicate()
	cogs.sort()
	var count: int = rings.size() * cogs.size()
	var easiest: String = "%d × %d" % [rings[0], cogs[cogs.size() - 1]]
	var hardest: String = "%d × %d" % [rings[rings.size() - 1], cogs[0]]
	var template: String = TranslationServer.translate("%d gears: %s the easiest, %s the hardest")
	return template % [count, easiest, hardest]


func _fill_lists() -> void:
	_brand.clear()
	_brand.add_item(tr("No make"))
	for brand: String in _choices.get("brands", PackedStringArray()):
		_brand.add_item(brand)
	_brand.add_item(tr("Other…"))
	# Makes are names: never translated.
	_brand.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_kind.clear()
	for entry: Dictionary in _choices.get("kinds", []):
		var kind_name: String = entry.get("name", "")
		var label: String = KINDS.get(kind_name, kind_name)
		_kind.add_item(tr(label))
	_tyre.clear()
	for tyre: Dictionary in _choices.get("tyres", []):
		var tyre_name: String = tyre.get("name", "")
		_tyre.add_item(tyre_name)
	_tyre.add_item(tr("Other wheel size…"))
	for pair: Array in [[_chainrings, "chainrings"], [_cassette, "cassettes"]]:
		var option: OptionButton = pair[0]
		option.clear()
		for preset: Dictionary in _choices.get(pair[1], []):
			var preset_name: String = preset.get("name", "")
			option.add_item(preset_name)
		option.add_item(tr("Custom…"))
	_crank.clear()
	for length: float in _choices.get("crank_lengths_m", PackedFloat64Array()):
		_crank.add_item(millimetres(length))
	_crank.add_item(tr("Custom…"))
	_shifting.clear()
	for mode: String in SHIFTING:
		_shifting.add_item(tr(SHIFTING[mode]))


## A crank length in millimetres as cranks are sold: "172.5 mm", "170 mm".
static func millimetres(length_m: float) -> String:
	var mm: float = snappedf(length_m * 1000.0, 0.5)
	var number: String = str(int(mm)) if is_equal_approx(mm, roundf(mm)) else "%.1f" % mm
	return TranslationServer.translate("%s mm") % number


## A preset chosen on `option` writes its teeth into `own`; "Custom…" keeps them there for the
## rider to change, with the cursor in the field.
func _on_teeth_chosen(option: OptionButton, own: LineEdit, key: String, index: int) -> void:
	var presets: Array = _choices.get(key, [])
	if index >= 0 and index < presets.size():
		var preset: Dictionary = presets[index]
		var teeth: PackedInt32Array = preset.get("teeth", PackedInt32Array())
		_write_teeth(own, teeth, _separator(key))
	elif index == option.item_count - 1:
		_focus.call_deferred(own)
	_redraw()


## Teeth the rider wrote select the preset that has them, or "Custom…".
func _on_teeth_written(option: OptionButton, own: LineEdit, key: String) -> void:
	var presets: Array = _choices.get(key, [])
	_match_teeth(option, presets, _written_teeth(own))
	_redraw()


## A length chosen on the list goes into the field; "Custom…" leaves it there to change.
func _on_crank_chosen(index: int) -> void:
	var cranks: PackedFloat64Array = _choices.get("crank_lengths_m", PackedFloat64Array())
	if index >= 0 and index < cranks.size():
		_own_crank.set_value_no_signal(cranks[index] * 1000.0)
	elif index == _crank.item_count - 1:
		_focus.call_deferred(_own_crank.get_line_edit())
	_redraw()


func _on_crank_written() -> void:
	_match_crank()
	_redraw()


## Selects the length on the list the field has, or "Custom…".
func _match_crank() -> void:
	var cranks: PackedFloat64Array = _choices.get("crank_lengths_m", PackedFloat64Array())
	_crank.select(_crank.item_count - 1)
	for i: int in range(cranks.size()):
		if absf(cranks[i] * 1000.0 - _own_crank.value) < 0.25:
			_crank.select(i)


func _separator(key: String) -> String:
	return "/" if key == "chainrings" else "-"


## Brings the rider's own field into view, ready to type in.
func _focus(field: LineEdit) -> void:
	if not is_inside_tree() or not field.is_visible_in_tree():
		return
	_form_scroll.ensure_control_visible(field)
	field.grab_focus()
	field.caret_column = field.text.length()


## Selects the preset of `presets` with `teeth`, or "Custom…"; either way writes them into
## `own`, joined by `separator`.
func _select_teeth(
	option: OptionButton, own: LineEdit, presets: Array, teeth: PackedInt32Array, separator: String
) -> void:
	_match_teeth(option, presets, teeth)
	_write_teeth(own, teeth, separator)


## Selects the preset of `presets` with `teeth`, or "Custom…" when none has them.
func _match_teeth(option: OptionButton, presets: Array, teeth: PackedInt32Array) -> void:
	option.select(option.item_count - 1)
	for i: int in range(presets.size()):
		var preset: Dictionary = presets[i]
		if preset.get("teeth", PackedInt32Array()) == teeth:
			option.select(i)


## Writes `teeth` into `own` joined by `separator`, largest chainring first as riders write them.
func _write_teeth(own: LineEdit, teeth: PackedInt32Array, separator: String) -> void:
	var words: PackedStringArray = []
	for t: int in teeth:
		words.append(str(t))
	if separator == "/":
		words.reverse()
	own.text = separator.join(words)


## The teeth in `own`, which always has those chosen: as many numbers as the rider wrote, in
## any order and with any separators, smallest first; the core keeps those it can use.
func _written_teeth(own: LineEdit) -> PackedInt32Array:
	var teeth: PackedInt32Array = []
	var regex: RegEx = RegEx.create_from_string("\\d+")
	for found: RegExMatch in regex.search_all(own.text):
		teeth.append(int(found.get_string()))
	teeth.sort()
	return teeth


func _on_kind_selected() -> void:
	var kinds: Array = _choices.get("kinds", [])
	var kind: Dictionary = (
		kinds[_kind.selected] if _kind.selected >= 0 and _kind.selected < kinds.size() else {}
	)
	var keep: String = (
		_positions[_position.selected]
		if _position.selected >= 0 and _position.selected < _positions.size()
		else ""
	)
	var positions: PackedStringArray = kind.get("positions", PackedStringArray())
	var usual: String = kind.get("usual_position", "hoods")
	_show_positions(keep if positions.has(keep) else usual)
	_redraw()


## Lists the positions the chosen kind offers and selects `chosen`, or the kind's usual one.
func _show_positions(chosen: String) -> void:
	var kinds: Array = _choices.get("kinds", [])
	var kind: Dictionary = (
		kinds[_kind.selected] if _kind.selected >= 0 and _kind.selected < kinds.size() else {}
	)
	_positions = kind.get("positions", PackedStringArray(["hoods"]))
	_position.clear()
	for position: String in _positions:
		var label: String = UPRIGHT if _positions.size() == 1 else POSITIONS.get(position, position)
		_position.add_item(tr(label))
	var usual: String = kind.get("usual_position", "hoods")
	var index: int = _positions.find(chosen)
	_position.select(index if index >= 0 else maxi(_positions.find(usual), 0))
	# Nothing to choose on a flat bar.
	_position.disabled = _positions.size() < 2


func _show_own_fields() -> void:
	_own_brand.visible = _brand.selected == _brand.item_count - 1
	_circumference.visible = _tyre.selected == _tyre.item_count - 1
	_redraw()


func _redraw() -> void:
	var shown: Dictionary = bike()
	_drawing.bike = shown
	var chainrings: PackedInt32Array = shown["chainrings"]
	var cassette: PackedInt32Array = shown["cassette"]
	_gears.text = gearing_text(chainrings, cassette)
	get_ok_button().disabled = chainrings.is_empty() or cassette.is_empty()
	# One chainring: no front derailleur to shift.
	_shifting.disabled = chainrings.size() < 2
