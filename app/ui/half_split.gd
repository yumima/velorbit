class_name HalfSplit
extends Container
## A device's drawing and what there is to set up on it (R393, R403): side by side, about half
## the width each (`settings_share` of it for the settings), where there is room; else the
## drawing over the settings, as in the sheet on a small screen or in the ride settings. A
## settings part wider than its share keeps its width and the drawing takes the rest, as long as
## that leaves the drawing room to be read.

const SEPARATION: float = 20.0
## The narrowest the two stand side by side in.
const SIDE_BY_SIDE_FROM: float = 700.0
## The narrowest the drawing gets beside the settings.
const DRAWING_WIDTH: float = 260.0

## The share of the width the settings take side by side: more than half for settings with
## long words in narrow columns, such as a shifter's actions.
var settings_share: float = 0.5
var _side: bool = false


func _init() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_EXPAND_FILL


## `drawing` and `settings` in a split of their own.
static func of(drawing: Control, settings: Control, share: float = 0.5) -> HalfSplit:
	var split: HalfSplit = HalfSplit.new()
	split.settings_share = share
	split.add_child(drawing)
	split.add_child(settings)
	return split


## Whether the drawing and the settings stand side by side now.
func side_by_side() -> bool:
	return _side


func _get_minimum_size() -> Vector2:
	# As wide as the widest part either way: standing side by side never widens the page.
	var parts: Array[Control] = _parts()
	var smallest: Vector2 = Vector2.ZERO
	for part: Control in parts:
		var own: Vector2 = part.get_combined_minimum_size()
		smallest.x = maxf(smallest.x, own.x)
		smallest.y = maxf(smallest.y, own.y) if _side else smallest.y + own.y
	if not _side and parts.size() > 1:
		smallest.y += SEPARATION
	return smallest


func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN:
		_arrange()


func _arrange() -> void:
	var parts: Array[Control] = _parts()
	if parts.is_empty():
		return
	if parts.size() == 1:
		fit_child_in_rect(parts[0], Rect2(Vector2.ZERO, size))
		return
	var drawing: Vector2 = parts[0].get_combined_minimum_size()
	var settings: Vector2 = parts[1].get_combined_minimum_size()
	var settings_width: float = maxf((size.x - SEPARATION) * settings_share, settings.x)
	var drawing_width: float = size.x - SEPARATION - settings_width
	var side: bool = size.x >= SIDE_BY_SIDE_FROM and drawing_width >= maxf(drawing.x, DRAWING_WIDTH)
	if side != _side:
		_side = side
		update_minimum_size()
	if _side:
		fit_child_in_rect(parts[0], Rect2(0.0, 0.0, drawing_width, size.y))
		fit_child_in_rect(parts[1], Rect2(drawing_width + SEPARATION, 0.0, settings_width, size.y))
		return
	var drawing_height: float = maxf(drawing.y, size.y - settings.y - SEPARATION)
	fit_child_in_rect(parts[0], Rect2(0.0, 0.0, size.x, drawing_height))
	fit_child_in_rect(parts[1], Rect2(0.0, drawing_height + SEPARATION, size.x, settings.y))


## The drawing and the settings, as far as shown.
func _parts() -> Array[Control]:
	var parts: Array[Control] = []
	for child: Node in get_children():
		var control: Control = child as Control
		if control != null and control.visible and not control.top_level:
			parts.append(control)
	return parts
