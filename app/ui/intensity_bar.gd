class_name IntensityBar
extends Control
## How a whole splits: one bar of blocks as wide as their shares, each with its percentage where
## it fits (R412), e.g. easy, moderate and hard riding.

const HEIGHT: float = 28.0
const GAP: float = 2.0
const FONT_SIZE: int = 13

var _shares: PackedFloat64Array = PackedFloat64Array()
var _colors: Array[Color] = []


func _init() -> void:
	custom_minimum_size = Vector2(0.0, HEIGHT)


## Blocks of `shares` (adding up to 1) in `colors`.
func set_shares(shares: PackedFloat64Array, colors: Array[Color]) -> void:
	_shares = shares
	_colors = colors
	queue_redraw()


func _draw() -> void:
	var font: Font = get_theme_default_font()
	var left: float = 0.0
	for i: int in range(_shares.size()):
		var width: float = _shares[i] * size.x
		if width <= GAP:
			left += width
			continue
		var block: Rect2 = Rect2(left, 0.0, width - GAP, HEIGHT)
		var box: StyleBoxFlat = StyleBoxFlat.new()
		box.bg_color = _colors[i]
		box.set_corner_radius_all(4)
		draw_style_box(box, block)
		var text: String = "%d %%" % roundi(_shares[i] * 100.0)
		var wide: float = font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		if wide + 16.0 <= block.size.x:
			draw_string(
				font,
				Vector2(left + 8.0, HEIGHT / 2.0 + FONT_SIZE * 0.36),
				text,
				HORIZONTAL_ALIGNMENT_LEFT,
				-1,
				FONT_SIZE,
				ChartKit.ink_on(_colors[i])
			)
		left += width
