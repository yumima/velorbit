class_name ChartKit
extends RefCounted
## What the analysis charts share: their colours, legends and readouts. Text is always in the
## screen's ink with a mark in the series' colour beside it, so it reads on light and dark
## screens whatever the colour (R411).

const FONT_SIZE: int = 12
const READOUT_SIZE: int = 13
const SWATCH: float = 10.0


## The three colours charts tell series apart by. They stay apart for colour-blind riders and
## keep at least 3:1 to the panels, so they differ between light and dark screens.
static func blue() -> Color:
	return Color("0b7fd0") if UiTheme.LIGHT else Color("2f96e8")


static func amber() -> Color:
	return Color("c07a00") if UiTheme.LIGHT else Color("c98500")


static func crimson() -> Color:
	return Color("b0235a") if UiTheme.LIGHT else Color("d6457a")


## Grid lines, there when looked for and quiet otherwise.
static func grid() -> Color:
	return Color(UiTheme.INK, 0.09)


## Black or white, whichever reads better on `fill`.
static func ink_on(fill: Color) -> Color:
	return Color("0b0b0b") if fill.srgb_to_linear().get_luminance() > 0.18 else Color.WHITE


## One entry of a legend: a short line in `color` (dashed if the series is) and the name, which
## follows the rider's language.
static func legend_key(text: String, color: Color, dashed: bool = false) -> HBoxContainer:
	var key: HBoxContainer = HBoxContainer.new()
	key.add_theme_constant_override("separation", 6)
	var mark: Control = Control.new()
	mark.custom_minimum_size = Vector2(16.0, SWATCH)
	mark.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	mark.draw.connect(
		func() -> void:
			for piece: Vector2 in [Vector2(0, 6), Vector2(10, 16)] if dashed else [Vector2(0, 16)]:
				mark.draw_rect(Rect2(piece.x, SWATCH / 2.0 - 1.5, piece.y - piece.x, 3.0), color)
	)
	key.add_child(mark)
	var label: Label = Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", FONT_SIZE)
	label.add_theme_color_override("font_color", UiTheme.TEXT)
	key.add_child(label)
	return key


## Writes `parts` (`[text, colour]`, no mark for a transparent colour) side by side on `canvas`
## from `left`, above a chart.
static func draw_readout(canvas: Control, left: float, parts: Array[Array]) -> void:
	var font: Font = canvas.get_theme_default_font()
	var baseline: float = READOUT_SIZE
	for part: Array in parts:
		var text: String = part[0]
		var color: Color = part[1]
		if color.a > 0.0:
			canvas.draw_rect(Rect2(left, baseline - 9.0, 8.0, 8.0), color)
			left += 13.0
		canvas.draw_string(
			font,
			Vector2(left, baseline),
			text,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			READOUT_SIZE,
			UiTheme.TEXT
		)
		left += (font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, READOUT_SIZE).x + 20.0)


## Where `event` points on a chart: the mouse over it, or a tap, which is a press without any
## motion before it. `Vector2.INF` for any other event.
static func pointed(event: InputEvent) -> Vector2:
	var button: InputEventMouseButton = event as InputEventMouseButton
	if button != null and not (button.pressed and button.button_index == MOUSE_BUTTON_LEFT):
		return Vector2.INF
	var mouse: InputEventMouse = event as InputEventMouse
	return Vector2.INF if mouse == null else mouse.position


## Whether `event` comes from a finger: what it points at stays read off once it lifts, where a
## mouse leaving the chart ends that.
static func is_touch(event: InputEvent) -> bool:
	return event.device == InputEvent.DEVICE_ID_EMULATION


## A round step between grid lines, giving about four of them up to `highest`.
static func value_step(highest: float) -> float:
	var rough: float = maxf(highest, 0.1) / 4.0
	var magnitude: float = pow(10.0, floorf(log(rough) / log(10.0)))
	for factor: float in [1.0, 2.0, 2.5, 5.0, 10.0]:
		if rough <= factor * magnitude:
			return factor * magnitude
	return 10.0 * magnitude


## Which of `count` weeks or months to name under a chart `width` wide, the widest name taking
## `widest`: every one if they fit, else every second, third and so on, ending with the latest.
static func label_indices(count: int, width: float, widest: float) -> Array[int]:
	var fitting: int = maxi(floori(width / (widest + 12.0)), 1)
	var stride: int = maxi(ceili(float(count) / fitting), 1)
	var indices: Array[int] = []
	for i: int in range((count - 1) % stride, count, stride):
		indices.append(i)
	return indices


## A figure under its caption, with a muted note below; `caption` follows the rider's language,
## `value` and `note` are shown as they are.
static func figure(caption: String, value: String, note: String) -> VBoxContainer:
	var cell: VBoxContainer = VBoxContainer.new()
	cell.add_theme_constant_override("separation", 0)
	cell.add_child(UiTheme.caption(caption))
	var number: Label = UiTheme.value(22)
	number.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	number.text = value
	cell.add_child(number)
	var below: Label = Label.new()
	below.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	below.text = note
	below.add_theme_font_size_override("font_size", 13)
	below.add_theme_color_override("font_color", UiTheme.MUTED)
	cell.add_child(below)
	return cell


## Takes the children out of `parent` at once, so that a container does not lay out those going
## away beside the new ones.
static func clear(parent: Node) -> void:
	for child: Node in parent.get_children():
		parent.remove_child(child)
		child.queue_free()
