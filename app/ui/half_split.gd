class_name HalfSplit
extends Container
## A device's drawing and what there is to set up on it (R393, R403): side by side, about half
## the width each (`settings_share` of it for the settings), where there is room; else the
## drawing over the settings, as in the sheet on a small screen or in the ride settings. A
## settings part wider than its share keeps its width and the drawing takes the rest, as long as
## that leaves the drawing room to be read.
##
## A device of two sides, such as a pair of shifters, can have settings for each: the left
## side's before the drawing and the right side's after it ([method around]), each taking half
## the settings' share. Without the room for three, the drawing stands over the two, side by
## side or, narrower still, one over the other.

const SEPARATION: float = 20.0
## The narrowest the two stand side by side in.
const SIDE_BY_SIDE_FROM: float = 700.0
## The narrowest the drawing gets beside the settings.
const DRAWING_WIDTH: float = 260.0

## The share of the width the settings take side by side: more than half for settings with
## long words in narrow columns, such as a shifter's actions.
var settings_share: float = 0.5
var _side: bool = false
## The settings before the drawing, if any: shown, they make the split one of three.
var _leading: Control
## Whether the two settings stand side by side under the drawing, in a split of three without
## the room for three across.
var _pair_under: bool = false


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


## `drawing` between the settings of its `left` and `right` sides, which together take `share`
## of the width; with `left` hidden, a split of `drawing` and `right` as [method of] makes.
static func around(drawing: Control, left: Control, right: Control, share: float) -> HalfSplit:
	var split: HalfSplit = HalfSplit.of(drawing, right, share)
	split._leading = left
	split.add_child(left)
	return split


## Whether the drawing and the settings stand side by side now.
func side_by_side() -> bool:
	return _side


func _get_minimum_size() -> Vector2:
	# As wide as the widest part either way: standing side by side never widens the page.
	var parts: Array[Control] = _parts()
	var smallest: Vector2 = Vector2.ZERO
	if parts.size() == 3 and not _side:
		var drawing: Vector2 = parts[0].get_combined_minimum_size()
		var right: Vector2 = parts[1].get_combined_minimum_size()
		var left: Vector2 = parts[2].get_combined_minimum_size()
		var under: float = maxf(left.y, right.y) if _pair_under else left.y + SEPARATION + right.y
		return Vector2(maxf(drawing.x, maxf(left.x, right.x)), drawing.y + SEPARATION + under)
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
	if parts.size() == 3:
		_arrange_three(parts[2], parts[0], parts[1])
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


## `left`'s settings, the `drawing` and `right`'s settings across, where each side gets its
## width and the drawing room to be read; else the drawing over the two.
func _arrange_three(left: Control, drawing: Control, right: Control) -> void:
	var left_min: Vector2 = left.get_combined_minimum_size()
	var right_min: Vector2 = right.get_combined_minimum_size()
	var drawing_min: Vector2 = drawing.get_combined_minimum_size()
	var side_width: float = maxf(
		(size.x - 2.0 * SEPARATION) * settings_share / 2.0, maxf(left_min.x, right_min.x)
	)
	var drawing_width: float = size.x - 2.0 * (SEPARATION + side_width)
	var side: bool = (
		size.x >= SIDE_BY_SIDE_FROM and drawing_width >= maxf(drawing_min.x, DRAWING_WIDTH)
	)
	var pair_under: bool = not side and size.x >= left_min.x + SEPARATION + right_min.x
	if side != _side or pair_under != _pair_under:
		_side = side
		_pair_under = pair_under
		update_minimum_size()
	if _side:
		fit_child_in_rect(left, Rect2(0.0, 0.0, side_width, size.y))
		fit_child_in_rect(drawing, Rect2(side_width + SEPARATION, 0.0, drawing_width, size.y))
		fit_child_in_rect(right, Rect2(size.x - side_width, 0.0, side_width, size.y))
		return
	var under: float = (
		maxf(left_min.y, right_min.y) if _pair_under else left_min.y + SEPARATION + right_min.y
	)
	var drawing_height: float = maxf(drawing_min.y, size.y - under - SEPARATION)
	fit_child_in_rect(drawing, Rect2(0.0, 0.0, size.x, drawing_height))
	var top: float = drawing_height + SEPARATION
	if _pair_under:
		var half: float = (size.x - SEPARATION) / 2.0
		fit_child_in_rect(left, Rect2(0.0, top, half, under))
		fit_child_in_rect(right, Rect2(half + SEPARATION, top, half, under))
		return
	fit_child_in_rect(left, Rect2(0.0, top, size.x, left_min.y))
	fit_child_in_rect(right, Rect2(0.0, top + left_min.y + SEPARATION, size.x, right_min.y))


## The drawing and the settings, as far as shown; in a split of three, the leading settings
## last.
func _parts() -> Array[Control]:
	var parts: Array[Control] = []
	for child: Node in get_children():
		var control: Control = child as Control
		if control != null and control.visible and not control.top_level and control != _leading:
			parts.append(control)
	if _leading != null and _leading.visible and parts.size() == 2:
		parts.append(_leading)
	return parts
