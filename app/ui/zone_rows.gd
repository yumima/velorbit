class_name ZoneRows
extends Control
## The time in each training zone as one row a zone (R412): its name, a bar against the longest,
## the time and its share of all.

const ROW: float = 24.0
const BAR: float = 10.0
const FONT_SIZE: int = 13
const TIME_WIDTH: float = 74.0
const SHARE_WIDTH: float = 48.0

## `[name, colour]` per zone, as `UiTheme.POWER_ZONES`.
var _zones: Array[Array] = []
var _seconds: PackedFloat64Array = PackedFloat64Array()


func set_zones(zones: Array[Array], seconds: PackedFloat64Array) -> void:
	_zones = zones
	_seconds = seconds
	custom_minimum_size = Vector2(380.0, ROW * zones.size())
	queue_redraw()


func _draw() -> void:
	var font: Font = get_theme_default_font()
	var total: float = 0.0
	var longest: float = 1.0
	for seconds: float in _seconds:
		total += seconds
		longest = maxf(longest, seconds)
	var names: PackedStringArray = PackedStringArray()
	var name_width: float = 0.0
	for i: int in range(_zones.size()):
		var zone_name: String = _zones[i][0]
		names.append("Z%d  %s" % [i + 1, tr(zone_name)])
		name_width = maxf(
			name_width, font.get_string_size(names[i], HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		)
	var left: float = name_width + 12.0
	var room: float = maxf(size.x - left - TIME_WIDTH - SHARE_WIDTH, 10.0)
	for i: int in range(mini(_zones.size(), _seconds.size())):
		var middle: float = (i + 0.5) * ROW
		var baseline: float = middle + FONT_SIZE * 0.36
		_text(font, names[i], 0.0, baseline, -1.0, UiTheme.TEXT)
		draw_rect(Rect2(left, middle - BAR / 2.0, room, BAR), Color(UiTheme.INK, 0.05))
		var color: Color = _zones[i][1]
		draw_rect(Rect2(left, middle - BAR / 2.0, room * _seconds[i] / longest, BAR), color)
		var minutes: int = roundi(_seconds[i] / 60.0)
		var time: String = "%d:%02d h" % [minutes / 60, minutes % 60]
		_text(font, time, left + room, baseline, TIME_WIDTH, UiTheme.TEXT)
		var share: String = "%d %%" % roundi(100.0 * _seconds[i] / maxf(total, 1.0))
		_text(font, share, left + room + TIME_WIDTH, baseline, SHARE_WIDTH, UiTheme.MUTED)


## `text` from `left`, or right-aligned in `width` if that is positive.
func _text(
	font: Font, text: String, left: float, baseline: float, width: float, color: Color
) -> void:
	var alignment: HorizontalAlignment = (
		HORIZONTAL_ALIGNMENT_RIGHT if width > 0.0 else HORIZONTAL_ALIGNMENT_LEFT
	)
	draw_string(font, Vector2(left, baseline), text, alignment, width, FONT_SIZE, color)
