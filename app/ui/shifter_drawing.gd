class_name ShifterDrawing
extends Control
## What the shifter's paddles do on the bike ridden (R381): each side's paddles drawn as on the
## controller, beside what a press of each does. The bike decides as much as the buttons: on a
## bike with one chainring the chainring paddles shift the cassette.


## A paddle or button: its mark, what it does on this bike (the core's action name, "" for
## nothing) and whether it does anything.
class Paddle:
	var mark: String
	var action: String
	var works: bool

	func _init(given_mark: String, given_action: String, given_works: bool) -> void:
		mark = given_mark
		action = given_action
		works = given_works


## One side of the handlebar, or one controller,: a caption and its paddles, top first.
class Pod:
	var caption: String
	var rows: Array[Paddle] = []

	func _init(given_caption: String) -> void:
		caption = given_caption


## The paddles drawn per shifter model, by side: a side's caption, then its paddles, each the
## core's button number (1–14) and its mark: "up" and "down" a paddle, others the button's
## printed symbol.
const SIDES: Dictionary[String, Array] = {
	"zwift_ride": [["Left", [[2, "up"], [12, "down"]]], ["Right", [[1, "up"], [11, "down"]]]],
	"zwift_click_v2": [["Left", [[2, "−"]]], ["Right", [[1, "+"]]]],
	"zwift_click": [["", [[1, "+"], [2, "−"]]]],
	"di2": [["D-Fly", [[1, "1"], [2, "2"], [3, "3"], [4, "4"]]]],
}
## Without a shifter the keyboard shifts, its keys fixed: the arrows a gear, the page keys the
## chainring.
const KEYBOARD: Array = [
	["Keyboard", [["↑", "shift_up"], ["↓", "shift_down"]]],
	["", [["Page Up", "chainring_outer"], ["Page Down", "chainring_inner"]]],
]
## The sides' captions, translated as they are drawn; "D-Fly" is Shimano's name.
# i18n-begin
const CAPTIONS: Array[String] = ["Left", "Right", "Keyboard"]
# i18n-end
const CHAINRING_ACTIONS: Array[String] = ["chainring_outer", "chainring_inner"]
## What a chainring shift does on a bike with one chainring: the cassette, the same way harder
## or easier (R381).
const ONE_CHAINRING: Dictionary[String, String] = {
	"chainring_outer": "cog_smaller",
	"chainring_inner": "cog_larger",
}
const COG_ACTIONS: Array[String] = ["cog_larger", "cog_smaller"]
## The chainring's paddles in orange, the cassette's in the accent the HUD gives the cog in use.
const CHAINRING_COLOR: Color = Color(0.98, 0.55, 0.2)
const FONT_SIZE: int = 14
const CAPTION_SIZE: int = 12
const ROW: float = 28.0
const CAPTION: float = 20.0
const MARK: float = 18.0
const POD_PADDING: float = 7.0
const TEXT_GAP: float = 10.0
const SIDE_GAP: float = 32.0

var _sides: Array[Pod] = []


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE


## Shows what the buttons of the shifter `model` ("" for none: the keyboard) do, from its
## button map as [method OrqwaApp.button_map] gives it, on a bike of `chainrings` chainrings.
func show_shifter(model: String, buttons: Array, chainrings: int) -> void:
	_sides.clear()
	if model.is_empty():
		for entry: Array in KEYBOARD:
			var caption: String = entry[0]
			var side: Pod = Pod.new(caption)
			for key: Array in entry[1]:
				var mark: String = key[0]
				var given: String = key[1]
				side.rows.append(_row(mark, given, chainrings))
			_sides.append(side)
	else:
		for entry: Array in SIDES.get(model, []):
			var caption: String = entry[0]
			var side: Pod = Pod.new(caption)
			for paddle: Array in entry[1]:
				var button: int = paddle[0]
				var mark: String = paddle[1]
				var presses: PackedStringArray = (
					buttons[button - 1] if button <= buttons.size() else PackedStringArray()
				)
				var action: String = presses[0] if not presses.is_empty() else ""
				side.rows.append(_row(mark, action, chainrings))
			_sides.append(side)
	_fit()
	queue_redraw()


func _row(mark: String, action: String, chainrings: int) -> Paddle:
	var done: String = ONE_CHAINRING.get(action, action) if chainrings < 2 else action
	return Paddle.new(mark, done, not done.is_empty())


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED or what == NOTIFICATION_THEME_CHANGED:
		_fit()
		queue_redraw()


func _draw() -> void:
	var font: Font = get_theme_default_font()
	var x: float = 0.0
	for side: Pod in _sides:
		if not side.caption.is_empty():
			draw_string(
				font,
				Vector2(x, CAPTION - 7.0),
				_caption(side.caption),
				HORIZONTAL_ALIGNMENT_LEFT,
				-1,
				CAPTION_SIZE,
				UiTheme.MUTED
			)
		var pod: float = _pod_width(font, side)
		_draw_pod(Rect2(x, CAPTION, pod, ROW * side.rows.size()))
		var text_x: float = x + pod + TEXT_GAP
		for i: int in range(side.rows.size()):
			var row: Paddle = side.rows[i]
			var middle: float = CAPTION + ROW * (i + 0.5)
			var color: Color = _mark_color(row.action) if row.works else Color(UiTheme.MUTED, 0.5)
			_draw_mark(font, row.mark, Vector2(x + pod / 2.0, middle), color)
			draw_string(
				font,
				Vector2(text_x, middle + FONT_SIZE * 0.35),
				_label(row),
				HORIZONTAL_ALIGNMENT_LEFT,
				-1,
				FONT_SIZE,
				UiTheme.INK if row.works else UiTheme.MUTED
			)
		x = text_x + _text_width(font, side) + SIDE_GAP


func _caption(caption: String) -> String:
	return tr(caption) if caption in CAPTIONS else caption


## What a press does, in words.
func _label(row: Paddle) -> String:
	if not row.works:
		return tr("Nothing")
	var label: String = ButtonDialog.ACTION_LABELS.get(row.action, row.action)
	return tr(label)


## The chainring's paddles in its colour, the cassette's in the accent, other shifts in ink.
func _mark_color(action: String) -> Color:
	if action in CHAINRING_ACTIONS:
		return CHAINRING_COLOR
	if action in COG_ACTIONS:
		return UiTheme.ACCENT
	return UiTheme.INK if action.begins_with("shift") else UiTheme.MUTED


func _draw_pod(rect: Rect2) -> void:
	var pod: StyleBoxFlat = StyleBoxFlat.new()
	pod.bg_color = Color(UiTheme.INK, 0.05)
	pod.border_color = Color(UiTheme.MUTED, 0.6)
	pod.set_border_width_all(1)
	pod.set_corner_radius_all(int(minf(rect.size.x, 24.0) / 2.0))
	draw_style_box(pod, rect)


## A paddle as a triangle pointing its way; a button as its printed symbol.
func _draw_mark(font: Font, mark: String, center: Vector2, color: Color) -> void:
	if mark == "up" or mark == "down":
		var half: float = MARK / 2.0
		var tip: float = -half * 0.7 if mark == "up" else half * 0.7
		draw_colored_polygon(
			PackedVector2Array(
				[
					center + Vector2(0.0, tip),
					center + Vector2(half, -tip),
					center + Vector2(-half, -tip),
				]
			),
			color
		)
		return
	var width: float = font.get_string_size(mark, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
	draw_string(
		font,
		center + Vector2(-width / 2.0, FONT_SIZE * 0.35),
		mark,
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		FONT_SIZE,
		color
	)


func _pod_width(font: Font, side: Pod) -> float:
	var widest: float = MARK
	for row: Paddle in side.rows:
		if row.mark != "up" and row.mark != "down":
			widest = maxf(
				widest, font.get_string_size(row.mark, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
			)
	return widest + 2.0 * POD_PADDING


func _text_width(font: Font, side: Pod) -> float:
	var widest: float = (
		font.get_string_size(_caption(side.caption), HORIZONTAL_ALIGNMENT_LEFT, -1, CAPTION_SIZE).x
		- _pod_width(font, side)
		- TEXT_GAP
	)
	for row: Paddle in side.rows:
		widest = maxf(
			widest, font.get_string_size(_label(row), HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		)
	return widest


## Asks for the room the sides take.
func _fit() -> void:
	var font: Font = get_theme_default_font()
	if font == null:
		return
	var width: float = 0.0
	var rows: int = 0
	for side: Pod in _sides:
		width += _pod_width(font, side) + TEXT_GAP + _text_width(font, side) + SIDE_GAP
		rows = maxi(rows, side.rows.size())
	var height: float = CAPTION + ROW * rows if rows > 0 else 0.0
	custom_minimum_size = Vector2(maxf(width - SIDE_GAP, 0.0), height)
