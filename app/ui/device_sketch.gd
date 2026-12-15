class_name DeviceSketch
extends VBoxContainer
## A device drawn as a line sketch in its details under Devices (R394), in the bike drawing's
## style: the trainer by its type with the bike's cassette to its teeth, each shifter with its
## buttons where they sit, the strap, the crank's power meter or cadence sensor, the phone
## remote's screen; each battery where it sits, filled to its level, the levels written under
## the drawing (R395). Marked spots say what each part is or does: hovered, or tapped on a touch
## screen, in a framed note beside them. A shifter's buttons are coloured by what they do on the
## bike ridden: the chainring's orange, the cassette's the accent.


## A marked spot: where it is on the sketch, its name and what it says; a button's action, the
## core's name ("" for none), colours it.
class Spot:
	var at: Vector2
	var radius: float
	var name: String
	var text: String
	var action: String
	var mark: String

	func _init(
		given_at: Vector2,
		given_name: String,
		given_text: String,
		given_action: String = "",
		given_mark: String = "",
		given_radius: float = 9.0
	) -> void:
		at = given_at
		name = given_name
		text = given_text
		action = given_action
		mark = given_mark
		radius = given_radius


## The sketch's own units: every drawing fits this box, scaled to the room it is given.
const BOX: Vector2 = Vector2(360.0, 220.0)
const HEIGHT: float = 290.0
const LINE: float = 2.2
## The most a sketch grows in a roomy window: centred in the rest.
const MAX_SCALE: float = 1.3
## The band above the drawing for the hint, and below it for the colours' legend.
const TOP_BAND: float = 24.0
const BOTTOM_BAND: float = 24.0
## The widest a note on a spot runs, and how far it keeps from the sketch's edges.
const NOTE_WIDTH: float = 300.0
const NOTE_MARGIN: float = 6.0
const NOTE_PADDING: float = 8.0
## The trainer's hub, where the bike's cassette sits, and its resistance unit.
const TRAINER_HUB: Vector2 = Vector2(258, 100)
const TRAINER_UNIT: Vector2 = Vector2(158, 140)
const NOTE_FONT: int = 13
## The lines in the bike drawing's colour.
const PARTS: Color = BikeDrawing.PARTS
## Where a shifter's buttons sit, per model: the core's button number (1–16), its printed mark
## ("up" and "down" for a paddle) and its place in [constant BOX] units. The Ride's left hood
## carries the arrows, the right one the letters, as on the controllers; the drop buttons at
## the tips and the levers Zwift steers and brakes with outboard.
const BUTTONS: Dictionary[String, Array] = {
	"zwift_ride":
	[
		[7, "↑", Vector2(100, 34)],
		[9, "←", Vector2(82, 52)],
		[10, "→", Vector2(118, 52)],
		[8, "↓", Vector2(100, 70)],
		[14, "LB", Vector2(100, 194)],
		[2, "up", Vector2(100, 128)],
		[12, "down", Vector2(100, 164)],
		[3, "Y", Vector2(260, 34)],
		[4, "Z", Vector2(242, 52)],
		[5, "A", Vector2(278, 52)],
		[6, "B", Vector2(260, 70)],
		[13, "RB", Vector2(260, 194)],
		[1, "up", Vector2(260, 128)],
		[11, "down", Vector2(260, 164)],
		[16, "ZL", Vector2(70, 146)],
		[15, "ZR", Vector2(290, 146)],
	],
	"zwift_click_v2":
	[
		[7, "↑", Vector2(110, 62)],
		[9, "←", Vector2(90, 82)],
		[10, "→", Vector2(130, 82)],
		[8, "↓", Vector2(110, 102)],
		[2, "−", Vector2(110, 150)],
		[3, "Y", Vector2(250, 62)],
		[4, "Z", Vector2(230, 82)],
		[5, "A", Vector2(270, 82)],
		[6, "B", Vector2(250, 102)],
		[1, "+", Vector2(250, 150)],
	],
	"zwift_click": [[1, "+", Vector2(180, 82)], [2, "−", Vector2(180, 138)]],
	"di2":
	[
		[1, "1", Vector2(100, 40)],
		[2, "2", Vector2(100, 74)],
		[3, "3", Vector2(260, 40)],
		[4, "4", Vector2(260, 74)],
	],
	"phone_remote":
	[
		[1, "1", Vector2(160, 46)],
		[2, "2", Vector2(200, 46)],
		[3, "", Vector2(160, 90)],
		[4, "", Vector2(200, 90)],
		[5, "", Vector2(160, 116)],
		[6, "", Vector2(200, 116)],
		[7, "", Vector2(160, 142)],
		[8, "", Vector2(200, 142)],
		[9, "", Vector2(160, 168)],
		[10, "", Vector2(200, 168)],
	],
}
## Where each device's batteries sit (R395): the reading's key for the battery, its place in
## [constant BOX] units and what holds it. A trainer runs on mains, the phone remote on the
## phone, a Di2 on its battery in the frame: none drawn.
const CELLS: Dictionary[String, Array] = {
	"zwift_ride":
	[
		["battery_left", Vector2(100, 104), "cell_controller"],
		["battery_right", Vector2(260, 104), "cell_controller"],
	],
	"zwift_click_v2":
	[
		["battery_left", Vector2(110, 126), "cell_pod"],
		["battery_right", Vector2(250, 126), "cell_pod"],
	],
	"zwift_click": [["battery", Vector2(180, 110), "cell_pod"]],
	"heart_rate": [["battery", Vector2(204, 110), "cell_strap"]],
	"cadence": [["battery", Vector2(258, 160), "cell_sensor"]],
	"power_meter": [["battery", Vector2(226, 92), "cell_meter"]],
}
## The batteries' keys in a reading, in the order their levels are written under the drawing.
const BATTERY_KEYS: Array[String] = ["battery", "battery_left", "battery_right"]
## A Click's two buttons are big; the phone's first two are, its grid's are not.
## The devices of a left and a right side, each with its own legend.
const TWO_SIDED: Array[String] = ["zwift_ride", "zwift_click_v2", "di2", "keyboard"]
## Where the Ride's and a Di2's hoods stand, left and right, on the handlebar.
const HOODS: Vector2 = Vector2(100, 260)
## How much of [constant BOX]'s width a drawing narrower than it takes, by kind: it is scaled to
## fit that, so a pair's hoods stand close and their button lists have the room.
const SPANS: Dictionary[String, float] = {"zwift_ride": 250.0, "di2": 250.0}
const BUTTON_RADIUS: Dictionary[String, float] = {"zwift_click": 16.0, "phone_remote": 9.0}
## What a chainring shift does on a bike with one chainring: the cassette, the same way harder
## or easier (R381).
const ONE_CHAINRING: Dictionary[String, String] = {
	"chainring_outer": "cog_smaller",
	"chainring_inner": "cog_larger",
}
const CHAINRING_ACTIONS: Array[String] = ["chainring_outer", "chainring_inner"]
const COG_ACTIONS: Array[String] = ["cog_larger", "cog_smaller"]
## The chainring's buttons in orange, the cassette's in the accent the HUD gives the cog in use.
const CHAINRING_COLOR: Color = Color(0.98, 0.55, 0.2)
## Without a shifter the keyboard shifts, its keys fixed (R381).
const KEYS: Array = [
	["↑", "shift_up", Vector2(110, 80)],
	["↓", "shift_down", Vector2(110, 130)],
	["Page Up", "chainring_outer", Vector2(250, 80)],
	["Page Down", "chainring_inner", Vector2(250, 130)],
]
## The names of the buttons by model, as the button mapping has them.
const BUTTON_NAMES: Dictionary[String, Array] = {
	"zwift_ride": ButtonDialog.RIDE_BUTTONS,
	"zwift_click_v2": ButtonDialog.CLICK_V2_BUTTONS,
	"zwift_click": ButtonDialog.CLICK_BUTTONS,
	"phone_remote": ButtonDialog.PHONE_BUTTONS,
}
# i18n-begin
const TEXTS: Dictionary[String, String] = {
	"hint": "Hover or tap a marked part.",
	"cassette": "Cassette",
	"cassette_text": "%s teeth: the gears of the bike ridden (Profile).",
	"unit": "Resistance unit",
	"unit_text": "Measures power and cadence; sets resistance from grade or ERG target.",
	"calibration": "Calibration",
	"calibration_text": "Calibrate: 1 min steady pedalling measures rollout and climb braking.",
	"power_meter": "Power meter",
	"power_meter_text": "Pedal or crank power meter; replaces trainer power and cadence.",
	"cadence": "Cadence sensor",
	"cadence_text": "On the crank arm: one pulse per revolution.",
	"strap": "Heart-rate strap",
	"strap_text": "Wet the electrodes; pod centred on the chest.",
	"channel": "D-Fly channel %d",
	"battery": "Battery",
	"battery_left": "Left battery",
	"battery_right": "Right battery",
	"cell_controller": "CR2032 coin cell inside the controller.",
	"cell_pod": "CR2032 coin cell inside the pod.",
	"cell_strap": "CR2032 coin cell behind the pod's cover.",
	"cell_sensor": "CR2032 coin cell inside the sensor.",
	"cell_meter": "Coin cell or rechargeable, by model: in the crank arm, spider or pedal.",
	"level": "%s: %d %%",
	"legend_chainring": "Chainring",
	"legend_cassette": "Cassette",
}
# i18n-end

var _kind: String = ""
var _spots: Array[Spot] = []
var _hovered: int = -1
var _chosen: int = -1
## The trainer's cassette, smallest cog first, drawn to its teeth.
var _cassette: PackedInt32Array = PackedInt32Array()
var _canvas: Control = Control.new()
## What the spot hovered or picked is or does, framed beside it within the sketch.
var _note: String = ""
## The batteries' levels as the device told them, by the reading's key (R395).
var _levels: Dictionary = {}
## Draws the sketch shown again, its texts in the language now chosen.
var _redraw: Callable = func() -> void: pass
## The batteries' levels in words under the drawing, a label each, read without hovering.
var _battery_row: HBoxContainer = HBoxContainer.new()
## A warning about the device under its drawing, in red; hidden while there is none.
var _warning: Label = Label.new()


func _init() -> void:
	_canvas.custom_minimum_size = Vector2(0, HEIGHT)
	_canvas.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_canvas.clip_contents = true
	# Hover and taps reach the canvas; the wheel and drags go on to scroll the page.
	_canvas.mouse_filter = Control.MOUSE_FILTER_PASS
	_canvas.draw.connect(_draw_sketch)
	_canvas.gui_input.connect(_on_input)
	_canvas.mouse_exited.connect(func() -> void: _hover(-1))
	add_child(_canvas)
	_battery_row.alignment = BoxContainer.ALIGNMENT_CENTER
	_battery_row.add_theme_constant_override("separation", 24)
	_battery_row.hide()
	add_child(_battery_row)
	_warning.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_warning.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_warning.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_warning.add_theme_font_size_override("font_size", 13)
	_warning.add_theme_color_override("font_color", UiTheme.DANGER_TEXT)
	_warning.hide()
	add_child(_warning)


## Draws the trainer, a direct-drive one, with the bike's `cassette` (smallest first).
func show_trainer(cassette: PackedInt32Array) -> void:
	_kind = "trainer"
	_redraw = show_trainer.bind(cassette)
	_cassette = cassette
	var spots: Array[Spot] = [
		Spot.new(TRAINER_UNIT, TEXTS["unit"], tr(TEXTS["unit_text"])),
		Spot.new(
			TRAINER_HUB + Vector2(52, -52), TEXTS["calibration"], tr(TEXTS["calibration_text"])
		),
	]
	if not cassette.is_empty():
		var teeth: String = str(cassette[0])
		if cassette.size() > 1:
			teeth += "-%d" % cassette[cassette.size() - 1]
		var text: String = tr(TEXTS["cassette_text"]) % teeth
		spots.push_front(Spot.new(TRAINER_HUB + Vector2(-22, -22), TEXTS["cassette"], text))
	_set_spots(spots)


## Draws a sensor of `kind` (the Devices tab's role: "power_meter", "cadence", "heart_rate").
func show_sensor(kind: String) -> void:
	_kind = kind
	_redraw = show_sensor.bind(kind)
	match kind:
		"heart_rate":
			_set_spots([Spot.new(Vector2(180, 110), TEXTS["strap"], tr(TEXTS["strap_text"]))])
		"cadence":
			_set_spots([Spot.new(Vector2(230, 150), TEXTS["cadence"], tr(TEXTS["cadence_text"]))])
		_:
			_set_spots(
				[Spot.new(Vector2(180, 110), TEXTS["power_meter"], tr(TEXTS["power_meter_text"]))]
			)


## Draws the shifter `model` ("" for none: the keyboard, "phone_remote" for the phone remote)
## with what each button's press, hold and double press do, from its button map as
## [method OrqwaApp.button_map] gives it, on a bike of `chainrings` chainrings.
func show_buttons(model: String, buttons: Array, chainrings: int) -> void:
	_kind = model if not model.is_empty() else "keyboard"
	_redraw = show_buttons.bind(model, buttons, chainrings)
	var spots: Array[Spot] = []
	if model.is_empty():
		for key: Array in KEYS:
			var label: String = key[0]
			var given: String = key[1]
			var place: Vector2 = key[2]
			var action: String = _on_bike(given, chainrings)
			spots.append(Spot.new(place, label, _label(action), action, label, 16.0))
	else:
		var names: Array = BUTTON_NAMES.get(model, [])
		# Only the kinds of press the device tells apart, as its button mapping offers them.
		var kinds: int = ButtonDialog.PRESSES.size()
		if (
			model
			in [ButtonDialog.ZWIFT_CLICK, ButtonDialog.ZWIFT_CLICK_V2, ButtonDialog.ZWIFT_RIDE]
		):
			kinds = ButtonDialog.CLICK_PRESSES
		elif model == ButtonDialog.PHONE_REMOTE:
			kinds = 1
		for button: Array in BUTTONS.get(model, []):
			var number: int = button[0]
			var presses: PackedStringArray = (
				buttons[number - 1] if number <= buttons.size() else PackedStringArray()
			)
			var action: String = ""
			var done: PackedStringArray = []
			for kind: int in range(mini(presses.size(), kinds)):
				if presses[kind].is_empty():
					continue
				var given: String = _on_bike(presses[kind], chainrings)
				action = given if action.is_empty() else action
				var label: String = _label(given)
				done.append(
					label if kind == 0 else "%s: %s" % [tr(ButtonDialog.PRESSES[kind]), label]
				)
			var button_name: String = (
				names[number - 1] if number <= names.size() else tr(TEXTS["channel"]) % number
			)
			var mark: String = button[1]
			var place: Vector2 = button[2]
			var radius: float = BUTTON_RADIUS.get(model, 8.0)
			if model == "phone_remote" and number <= 2:
				radius = 14.0
			var text: String = " · ".join(done) if not done.is_empty() else _label("")
			spots.append(Spot.new(place, button_name, text, action, mark, radius))
	_set_spots(spots)


## Each marked spot's name, as given (untranslated), and the action it does ("" for a part).
func spots() -> Array[Dictionary]:
	var listed: Array[Dictionary] = []
	for spot: Spot in _spots:
		listed.append({"name": spot.name, "action": spot.action, "text": spot.text})
	return listed


## What the caption under the sketch says now.
func caption() -> String:
	return _note if _lit() >= 0 else tr(TEXTS["hint"])


## Picks spot `index` as a tap would, -1 for none.
func choose(index: int) -> void:
	_chosen = index
	_show_caption()


## Shows the batteries' `levels`, as [method DeviceItem.battery_levels] gives them: each cell
## filled to its level, the levels written under the drawing; none while untold.
func show_batteries(levels: Dictionary) -> void:
	if levels == _levels:
		return
	_levels = levels
	_show_levels()
	_canvas.queue_redraw()


## Warns of the device under its drawing with `text`, already translated; none while empty.
func show_note(text: String) -> void:
	_warning.text = text
	_warning.visible = not text.is_empty()


## The warning under the drawing; empty while there is none.
func note() -> String:
	return _warning.text if _warning.visible else ""


## The levels written under the drawing, as the device told them.
func battery_texts() -> PackedStringArray:
	var texts: PackedStringArray = PackedStringArray()
	for label: Node in _battery_row.get_children():
		texts.append((label as Label).text)
	return texts


func _show_levels() -> void:
	for label: Node in _battery_row.get_children():
		_battery_row.remove_child(label)
		label.queue_free()
	for key: String in BATTERY_KEYS:
		if not _levels.has(key):
			continue
		var level: int = _levels[key]
		var label: Label = Label.new()
		label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		label.text = tr(TEXTS["level"]) % [tr(TEXTS[key]), level]
		label.add_theme_color_override("font_color", UiTheme.MUTED)
		_battery_row.add_child(label)
	_battery_row.visible = _battery_row.get_child_count() > 0


## Shows `given` and the device's batteries; a part hovered or picked stays so when the spots
## are the same as before.
func _set_spots(given: Array[Spot]) -> void:
	for cell: Array in CELLS.get(_kind, []):
		var key: String = cell[0]
		var place: Vector2 = cell[1]
		var holder: String = cell[2]
		given.append(Spot.new(place, TEXTS[key], tr(TEXTS[holder]), key, "", 11.0))
	if not _same(given):
		_hovered = -1
		_chosen = -1
	_spots = given
	_show_caption()
	_canvas.queue_redraw()


func _same(given: Array[Spot]) -> bool:
	if given.size() != _spots.size():
		return false
	for i: int in range(given.size()):
		if given[i].name != _spots[i].name or given[i].at != _spots[i].at:
			return false
	return true


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		_redraw.call()
		_show_levels()


## A chainring shift on a bike with one chainring shifts the cassette (R381).
static func _on_bike(action: String, chainrings: int) -> String:
	return ONE_CHAINRING.get(action, action) if chainrings < 2 else action


func _label(action: String) -> String:
	if action.is_empty():
		return tr("Nothing")
	var label: String = ButtonDialog.ACTION_LABELS.get(action, action)
	return tr(label)


func _on_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_hover(_spot_at((event as InputEventMouseMotion).position))
	elif event is InputEventMouseButton:
		var click: InputEventMouseButton = event
		if click.pressed and click.button_index == MOUSE_BUTTON_LEFT:
			choose(_spot_at(click.position))
	elif event is InputEventScreenTouch:
		var touch: InputEventScreenTouch = event
		if touch.pressed:
			choose(_spot_at(touch.position))


func _hover(index: int) -> void:
	if index == _hovered:
		return
	_hovered = index
	_show_caption()
	_canvas.queue_redraw()


## The spot under `point` (canvas pixels), -1 for none; a finger gets room around it.
func _spot_at(point: Vector2) -> int:
	var nearest: int = -1
	var best: float = INF
	for i: int in range(_spots.size()):
		var spot: Spot = _spots[i]
		var reach: float = (spot.radius + 10.0) * _scale()
		var distance: float = point.distance_to(_at(spot.at))
		if distance <= reach and distance < best:
			best = distance
			nearest = i
	return nearest


func _show_caption() -> void:
	var index: int = _lit()
	_note = ""
	if index >= 0:
		var spot: Spot = _spots[index]
		_note = "%s: %s" % [tr(spot.name), spot.text]
	_canvas.queue_redraw()


static func _is_cell(spot: Spot) -> bool:
	return spot.action.begins_with("battery")


## The spot hovered, else the one picked; -1 for none.
func _lit() -> int:
	var index: int = _hovered if _hovered >= 0 else _chosen
	return index if index < _spots.size() else -1


## The note on the spot lit, framed and wrapped beside it, on the side with room, kept inside
## the sketch.
func _draw_note() -> void:
	var spot: Spot = _spots[_lit()]
	var font: Font = get_theme_default_font()
	var text: TextParagraph = TextParagraph.new()
	text.add_string(_note, font, NOTE_FONT)
	text.width = minf(NOTE_WIDTH, _canvas.size.x - 2.0 * NOTE_MARGIN) - 2.0 * NOTE_PADDING
	var note: Vector2 = text.get_size() + Vector2.ONE * 2.0 * NOTE_PADDING
	var center: Vector2 = _at(spot.at)
	var reach: float = spot.radius * _scale() + 12.0
	var x: float = center.x + reach
	if x + note.x > _canvas.size.x - NOTE_MARGIN:
		x = center.x - reach - note.x
	var top_left: Vector2 = Vector2(
		clampf(x, NOTE_MARGIN, maxf(NOTE_MARGIN, _canvas.size.x - note.x - NOTE_MARGIN)),
		clampf(
			center.y - note.y / 2.0,
			NOTE_MARGIN,
			maxf(NOTE_MARGIN, _canvas.size.y - note.y - NOTE_MARGIN)
		)
	)
	var frame: StyleBoxFlat = StyleBoxFlat.new()
	frame.bg_color = Color(UiTheme.PAGE, 0.96)
	frame.border_color = Color(UiTheme.ACCENT, 0.8)
	frame.set_border_width_all(1)
	frame.set_corner_radius_all(8)
	_canvas.draw_style_box(frame, Rect2(top_left, note))
	text.draw(_canvas.get_canvas_item(), top_left + Vector2.ONE * NOTE_PADDING, UiTheme.INK)


## The room the drawing has: the canvas less the hint's band above and the legend's below.
func _room() -> Vector2:
	return _canvas.size - Vector2(0.0, TOP_BAND + BOTTOM_BAND)


func _scale() -> float:
	var span: float = SPANS.get(_kind, BOX.x)
	return minf(minf(_room().x / span, _room().y / BOX.y), MAX_SCALE)


## A point of [constant BOX] on the canvas, the sketch centred in its room.
func _at(point: Vector2) -> Vector2:
	var scale: float = _scale()
	return (_room() - BOX * scale) / 2.0 + Vector2(0.0, TOP_BAND) + point * scale


func _draw_sketch() -> void:
	if _scale() <= 0.0:
		return
	match _kind:
		"trainer":
			_draw_trainer()
		"heart_rate":
			_draw_strap()
		"power_meter", "cadence":
			_draw_crank(_kind == "cadence")
		"zwift_ride", "di2":
			_draw_bar()
			_draw_hood(HOODS.x)
			_draw_hood(HOODS.y)
		"zwift_click_v2":
			_draw_pod(Rect2(66, 36, 88, 140))
			_draw_pod(Rect2(206, 36, 88, 140))
		"zwift_click":
			_draw_pod(Rect2(148, 50, 64, 120))
		"phone_remote":
			_draw_phone()
		"keyboard":
			pass
	for i: int in range(_spots.size()):
		_draw_spot(_spots[i], i == _hovered or i == _chosen)
	if _lit() < 0 and not _spots.is_empty():
		var font: Font = get_theme_default_font()
		var hint: String = tr(TEXTS["hint"])
		_canvas.draw_string(
			font,
			Vector2(0.0, TOP_BAND / 2.0 + 4.0),
			hint,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			12,
			UiTheme.MUTED
		)
	_draw_legend()
	if _lit() >= 0:
		_draw_note()


func _line(from: Vector2, to: Vector2, color: Color = PARTS, width: float = LINE) -> void:
	_canvas.draw_line(_at(from), _at(to), color, width * _scale(), true)


func _ring(center: Vector2, radius: float, color: Color = PARTS, width: float = LINE) -> void:
	_canvas.draw_arc(_at(center), radius * _scale(), 0.0, TAU, 64, color, width * _scale(), true)


## A direct-drive trainer, side on, as most are built: the disc at the back with the bike's
## cassette on its hub, drawn to its teeth; the body in front with the carry handle on top and
## the resistance unit low in it; the rail along the floor on its feet.
func _draw_trainer() -> void:
	var hub: Vector2 = TRAINER_HUB
	_ring(hub, 74.0)
	_ring(hub, 66.0, Color(PARTS, 0.35), 1.0)
	for i: int in range(16):
		var out: Vector2 = Vector2.from_angle(TAU * i / 16.0)
		_line(hub + out * 38.0, hub + out * 64.0, Color(PARTS, 0.25), 1.0)
	var body: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in [
		Vector2(112, 48),
		Vector2(196, 48),
		Vector2(214, 120),
		Vector2(206, 186),
		Vector2(120, 186),
		Vector2(104, 120),
		Vector2(112, 48),
	]:
		body.append(_at(point))
	_canvas.draw_colored_polygon(body.slice(0, body.size() - 1), UiTheme.PAGE)
	_canvas.draw_polyline(body, PARTS, LINE * _scale(), true)
	var handle: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in [Vector2(128, 48), Vector2(134, 20), Vector2(176, 20), Vector2(182, 48)]:
		handle.append(_at(point))
	_canvas.draw_polyline(handle, PARTS, LINE * _scale(), true)
	_ring(TRAINER_UNIT, 30.0, Color(PARTS, 0.8))
	_ring(TRAINER_UNIT, 6.0, Color(PARTS, 0.6), 1.4)
	_line(Vector2(40, 206), Vector2(330, 206), PARTS, LINE * 2.2)
	for x: float in [40.0, 330.0]:
		_line(Vector2(x, 198), Vector2(x, 212), PARTS, LINE * 2.6)
	_line(Vector2(150, 186), Vector2(150, 206), PARTS, LINE * 1.6)
	for teeth: int in _cassette:
		_ring(hub, 4.0 + teeth * 0.85, Color(UiTheme.ACCENT, 0.7), 1.0)
	_canvas.draw_circle(_at(hub), 4.0 * _scale(), PARTS)


## A chest strap: its band, the pod in the middle with its electrodes either side.
func _draw_strap() -> void:
	var band: PackedVector2Array = PackedVector2Array()
	for i: int in range(33):
		var angle: float = PI + PI * i / 32.0
		band.append(_at(Vector2(180, 170) + Vector2(cos(angle) * 160.0, sin(angle) * 80.0)))
	_canvas.draw_polyline(band, PARTS, LINE * _scale(), true)
	var pod: Rect2 = Rect2(_at(Vector2(142, 90)), Vector2(76, 40) * _scale())
	var box: StyleBoxFlat = StyleBoxFlat.new()
	box.bg_color = Color(UiTheme.INK, 0.05)
	box.border_color = PARTS
	box.set_border_width_all(maxi(1, roundi(LINE * _scale())))
	box.set_corner_radius_all(roundi(18.0 * _scale()))
	_canvas.draw_style_box(box, pod)
	for x: float in [102.0, 258.0]:
		_line(Vector2(x - 16.0, 110), Vector2(x + 16.0, 110), Color(PARTS, 0.5), LINE * 3.0)


## A crank, side on: the chainring with its teeth, the arm and its pedal; with a cadence
## sensor on the arm, or the power meter at the spider.
func _draw_crank(cadence: bool) -> void:
	var spindle: Vector2 = Vector2(180, 110)
	_ring(spindle, 60.0)
	for i: int in range(40):
		var angle: float = TAU * i / 40.0
		var out: Vector2 = Vector2(cos(angle), sin(angle))
		_line(spindle + out * 60.0, spindle + out * 64.0, PARTS, 1.2)
	_ring(spindle, 18.0, PARTS if not cadence else Color(PARTS, 0.6))
	var pedal: Vector2 = Vector2(250, 196)
	_line(spindle, pedal, PARTS, LINE * 3.0)
	_line(pedal + Vector2(-20, 0), pedal + Vector2(20, 0), PARTS, LINE * 2.0)
	if cadence:
		var pod: Vector2 = Vector2(230, 150)
		_canvas.draw_circle(_at(pod), 7.0 * _scale(), Color(UiTheme.INK, 0.08))


## The handlebar between the hoods, as the rider sees it, its stem clamp in the middle.
func _draw_bar() -> void:
	var bar: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in [
		Vector2(HOODS.x + 30, 20),
		Vector2(HOODS.x + 48, 10),
		Vector2(HOODS.y - 48, 10),
		Vector2(HOODS.y - 30, 20),
	]:
		bar.append(_at(point))
	_canvas.draw_polyline(bar, PARTS, LINE * 2.4 * _scale(), true)
	var clamp: Rect2 = Rect2(_at(Vector2(168, 2)), Vector2(24, 16) * _scale())
	_canvas.draw_rect(clamp, Color(UiTheme.INK, 0.04))
	_canvas.draw_rect(clamp, PARTS, false, LINE * _scale())


## A shifter's hood as the rider sees it, centred on `x`: its body with the buttons on top,
## the lever below with the paddles.
func _draw_hood(x: float) -> void:
	var outline: PackedVector2Array = PackedVector2Array()
	for point: Vector2 in [
		Vector2(-30, 22),
		Vector2(-22, 12),
		Vector2(22, 12),
		Vector2(30, 22),
		Vector2(34, 96),
		Vector2(18, 108),
		Vector2(14, 196),
		Vector2(0, 206),
		Vector2(-14, 196),
		Vector2(-18, 108),
		Vector2(-34, 96),
		Vector2(-30, 22),
	]:
		outline.append(_at(Vector2(x + point.x, point.y)))
	_canvas.draw_colored_polygon(outline.slice(0, outline.size() - 1), Color(UiTheme.INK, 0.04))
	_canvas.draw_polyline(outline, PARTS, LINE * _scale(), true)


func _draw_pod(rect: Rect2) -> void:
	var box: StyleBoxFlat = StyleBoxFlat.new()
	box.bg_color = Color(UiTheme.INK, 0.04)
	box.border_color = PARTS
	box.set_border_width_all(maxi(1, roundi(LINE * _scale())))
	box.set_corner_radius_all(roundi(minf(rect.size.x, rect.size.y) * 0.4 * _scale()))
	_canvas.draw_style_box(box, Rect2(_at(rect.position), rect.size * _scale()))


## The phone remote's screen: the two big buttons on top, the grid of eight below.
func _draw_phone() -> void:
	_draw_pod(Rect2(130, 10, 100, 200))
	_line(Vector2(168, 198), Vector2(192, 198), PARTS, LINE)


## A spot: a button in the colour of what it does, with its mark; a part as a ring to hover.
func _draw_spot(spot: Spot, lit: bool) -> void:
	var center: Vector2 = _at(spot.at)
	var radius: float = spot.radius * _scale()
	if _is_cell(spot):
		var cell: Vector2 = BatteryGauge.CELL * _scale()
		var level: int = _levels.get(spot.action, -1)
		BatteryGauge.paint(_canvas, Rect2(center - cell / 2.0, cell), level)
		if lit:
			_canvas.draw_arc(
				center, radius * 1.3, 0.0, TAU, 32, UiTheme.ACCENT, 2.0 * _scale(), true
			)
		return
	var is_button: bool = _kind not in ["trainer", "heart_rate", "power_meter", "cadence"]
	if not is_button:
		var ring: Color = Color(UiTheme.ACCENT, 0.9 if lit else 0.5)
		var width: float = (2.0 if lit else 1.2) * _scale()
		_canvas.draw_circle(center, radius * 0.45, UiTheme.ACCENT)
		_canvas.draw_arc(center, radius * (1.3 if lit else 1.0), 0.0, TAU, 32, ring, width, true)
		return
	var color: Color = _color(spot.action)
	if spot.mark.length() > 2 and spot.mark not in ["up", "down"]:
		# A key with a name, such as Page Up: a keycap as wide as its name.
		var font: Font = get_theme_default_font()
		var size_px: int = roundi(12.0 * _scale())
		var width: float = font.get_string_size(spot.mark, HORIZONTAL_ALIGNMENT_LEFT, -1, size_px).x
		var cap: Rect2 = Rect2(
			center - Vector2(width / 2.0 + 8.0, radius), Vector2(width + 16.0, radius * 2.0)
		)
		var box: StyleBoxFlat = StyleBoxFlat.new()
		box.bg_color = Color(color, 0.85 if lit else 0.25)
		box.border_color = color
		box.set_border_width_all(1)
		box.set_corner_radius_all(6)
		_canvas.draw_style_box(box, cap)
		_canvas.draw_string(
			font,
			center + Vector2(-width / 2.0, size_px * 0.35),
			spot.mark,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			size_px,
			UiTheme.INK
		)
		return
	_canvas.draw_circle(center, radius, Color(color, 0.95 if lit else 0.35))
	_canvas.draw_arc(center, radius, 0.0, TAU, 32, color, 1.5 * _scale(), true)
	if spot.mark == "up" or spot.mark == "down":
		var tip: float = -radius * 0.5 if spot.mark == "up" else radius * 0.5
		(
			_canvas
			. draw_colored_polygon(
				PackedVector2Array(
					[
						center + Vector2(0, tip),
						center + Vector2(radius * 0.55, -tip),
						center + Vector2(-radius * 0.55, -tip),
					]
				),
				UiTheme.INK
			)
		)
	elif not spot.mark.is_empty():
		var font: Font = get_theme_default_font()
		var size_px: int = roundi(11.0 * _scale())
		var width: float = font.get_string_size(spot.mark, HORIZONTAL_ALIGNMENT_LEFT, -1, size_px).x
		_canvas.draw_string(
			font,
			center + Vector2(-width / 2.0, size_px * 0.35),
			spot.mark,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			size_px,
			UiTheme.INK
		)


## Under each side of a shifter, what the colours of its buttons mean.
func _draw_legend() -> void:
	var legend: Array = [
		[CHAINRING_COLOR, TEXTS["legend_chainring"], CHAINRING_ACTIONS],
		[UiTheme.ACCENT, TEXTS["legend_cassette"], COG_ACTIONS],
	]
	# A device of two sides has a legend under each; one of a single body, under it.
	var sides: Array[bool] = [true]
	if _kind in TWO_SIDED:
		sides.append(false)
	for left: bool in sides:
		var entries: Array = []
		var xs: Array[float] = []
		for spot: Spot in _spots:
			if sides.size() > 1 and (spot.at.x < BOX.x / 2.0) != left:
				continue
			if spot.action in CHAINRING_ACTIONS or spot.action in COG_ACTIONS:
				xs.append(spot.at.x)
			for entry: Array in legend:
				var actions: Array[String] = entry[2]
				if spot.action in actions and entry not in entries:
					entries.append(entry)
		if not xs.is_empty():
			var lowest: float = xs.min()
			var highest: float = xs.max()
			_draw_legend_at((lowest + highest) / 2.0, entries)


## `entries` of the legend centred under `x` ([constant BOX] units), in the band below.
func _draw_legend_at(x: float, entries: Array) -> void:
	var font: Font = get_theme_default_font()
	var widths: Array[float] = []
	var total: float = 0.0
	for entry: Array in entries:
		var key: String = entry[1]
		widths.append(14.0 + font.get_string_size(tr(key), HORIZONTAL_ALIGNMENT_LEFT, -1, 12).x)
		total += widths[-1] + 10.0
	var left: float = clampf(
		_at(Vector2(x, 0)).x - (total - 10.0) / 2.0, 4.0, _canvas.size.x - total
	)
	# Under the drawing; the keyboard has none, so under its keys.
	var bottom: float = BOX.y
	if _kind == "keyboard":
		bottom = KEYS[KEYS.size() - 1][2].y + 30.0
	var y: float = minf(_at(Vector2(0, bottom)).y + 16.0, _canvas.size.y - 6.0)
	for i: int in range(entries.size()):
		var color: Color = entries[i][0]
		var key: String = entries[i][1]
		_canvas.draw_circle(Vector2(left + 5.0, y - 4.0), 5.0, color)
		_canvas.draw_string(
			font, Vector2(left + 14.0, y), tr(key), HORIZONTAL_ALIGNMENT_LEFT, -1, 12, UiTheme.MUTED
		)
		left += widths[i] + 10.0


## A button in the colour of what it does: the chainring's, the cassette's, another shift's,
## anything else's; muted when it does nothing.
static func _color(action: String) -> Color:
	if action.is_empty():
		return Color(UiTheme.MUTED, 0.6)
	if action in CHAINRING_ACTIONS:
		return CHAINRING_COLOR
	if action in COG_ACTIONS:
		return UiTheme.ACCENT
	return UiTheme.INK if action.begins_with("shift") else UiTheme.MUTED
