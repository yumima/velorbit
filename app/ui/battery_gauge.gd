class_name BatteryGauge
extends Control
## How full a device's battery is (R395): a small cell filled to its level, green, amber under
## half, red under a fifth, with the level in percent; "L" or "R" before it for a pair's side
## (a Zwift Ride's controllers, a Click v2's pods). The Devices list shows it in an entry, and
## [DeviceSketch] draws the same cell where the battery sits.

## The cell's body, without its terminal, in interface units.
const CELL: Vector2 = Vector2(20, 10)
const GAP: float = 4.0
const FONT_SIZE: int = 12
## Below these levels in percent the cell turns amber, then red.
const LOW: int = 50
const EMPTY: int = 20

var _level: int = -1
var _side: String = ""


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	size_flags_vertical = Control.SIZE_SHRINK_CENTER


## Shows `level` in percent, -1 while untold; `side` is "L", "R" or "" for a device's own.
func show_level(level: int, side: String = "") -> void:
	_level = level
	_side = side
	update_minimum_size()
	queue_redraw()


func _get_minimum_size() -> Vector2:
	var font: Font = get_theme_default_font()
	var width: float = CELL.x + 2.0 + GAP
	if font != null:
		width += font.get_string_size(_text(), HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
	return Vector2(ceilf(width), maxf(CELL.y, FONT_SIZE + 4.0))


func _draw() -> void:
	var font: Font = get_theme_default_font()
	var text_x: float = 0.0
	if not _side.is_empty():
		draw_string(
			font,
			Vector2(0.0, size.y / 2.0 + FONT_SIZE * 0.35),
			_side,
			HORIZONTAL_ALIGNMENT_LEFT,
			-1,
			FONT_SIZE,
			UiTheme.MUTED
		)
		text_x = font.get_string_size(_side, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x + GAP
	paint(self, Rect2(Vector2(text_x, (size.y - CELL.y) / 2.0), CELL), _level)
	draw_string(
		font,
		Vector2(text_x + CELL.x + 2.0 + GAP, size.y / 2.0 + FONT_SIZE * 0.35),
		_percent(),
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		FONT_SIZE,
		UiTheme.MUTED
	)


func _text() -> String:
	return (_side + " " if not _side.is_empty() else "") + _percent()


func _percent() -> String:
	return "%d %%" % _level if _level >= 0 else "–"


## Draws a battery cell in `rect` on `item` (from its draw), filled to `level` in percent;
## -1 draws it empty, as untold.
static func paint(item: CanvasItem, rect: Rect2, level: int) -> void:
	var line: float = maxf(1.0, rect.size.y / 8.0)
	var nub: Rect2 = Rect2(
		rect.end.x, rect.position.y + rect.size.y * 0.3, line * 1.6, rect.size.y * 0.4
	)
	item.draw_rect(rect, UiTheme.MUTED, false, line)
	item.draw_rect(nub, UiTheme.MUTED)
	if level < 0:
		return
	var inner: Rect2 = rect.grow(-line * 1.5)
	inner.size.x *= clampf(level / 100.0, 0.0, 1.0)
	item.draw_rect(inner, color(level))


## The colour of a battery at `level` percent.
static func color(level: int) -> Color:
	if level < EMPTY:
		return UiTheme.DANGER
	return UiTheme.WARNING if level < LOW else UiTheme.SUCCESS
