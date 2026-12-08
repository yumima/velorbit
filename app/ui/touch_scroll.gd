class_name TouchScroll
extends Node
## Lets a page's controls pass pointer input to its ScrollContainer (#381), which owns the
## drag threshold, inertia and cancellation of button presses once a swipe starts.

## Finger travel that tells a swipe along the page from a drag along a slider (R361).
const SLIDER_DECISION: float = 12.0

## The slider under the finger, its value before the touch, and how far the finger went.
var _slider: Slider = null
var _slider_value: float = 0.0
var _travel: Vector2 = Vector2.ZERO
var _decided: bool = false
var _deadzone: int = 0


func _ready() -> void:
	if not DisplayServer.is_touchscreen_available():
		return
	var scroll: ScrollContainer = get_parent() as ScrollContainer
	scroll.child_entered_tree.connect(_watch)
	for child: Node in scroll.get_children():
		_watch(child)


func _watch(node: Node) -> void:
	# Nested scroll areas own their gestures; popup windows are outside the page.
	if node == self or node is ScrollContainer or node is ScrollBar or node is Window:
		return
	var control: Control = node as Control
	if control != null and control.mouse_filter == Control.MOUSE_FILTER_STOP:
		control.mouse_filter = Control.MOUSE_FILTER_PASS
	var button: BaseButton = node as BaseButton
	if button != null:
		# Menus normally open on finger-down, before scrolling can cancel the tap.
		button.action_mode = BaseButton.ACTION_MODE_BUTTON_RELEASE
	var slider: HSlider = node as HSlider
	if slider != null and not slider.gui_input.is_connected(_slider_input):
		# A slider follows the finger from the moment it lands and never takes the event, so
		# the page and the slider would both move under one swipe.
		slider.gui_input.connect(_slider_input.bind(slider))
	if not node.child_entered_tree.is_connected(_watch):
		node.child_entered_tree.connect(_watch)
	for child: Node in node.get_children():
		_watch(child)


## Runs before the slider sees the event (the signal comes first), and before the page.
func _slider_input(event: InputEvent, slider: Slider) -> void:
	var scroll: ScrollContainer = get_parent() as ScrollContainer
	var press: InputEventMouseButton = event as InputEventMouseButton
	if press != null and press.button_index == MOUSE_BUTTON_LEFT:
		if press.pressed:
			_slider = slider
			_slider_value = slider.value
			_travel = Vector2.ZERO
			_decided = false
			_deadzone = scroll.scroll_deadzone
			# The page waits until the finger has shown which way it is going.
			scroll.scroll_deadzone = maxi(_deadzone, ceili(SLIDER_DECISION))
		elif slider == _slider:
			# Editable again before the slider handles the release, so its drag ends.
			slider.editable = true
			scroll.scroll_deadzone = _deadzone
			_slider = null
		return
	var motion: InputEventMouseMotion = event as InputEventMouseMotion
	if motion == null or slider != _slider or _decided:
		return
	_travel += motion.relative
	if maxf(absf(_travel.x), absf(_travel.y)) <= SLIDER_DECISION:
		return
	_decided = true
	if absf(_travel.y) > absf(_travel.x):
		# A swipe along the page: the slider ignores the rest and keeps its value.
		slider.editable = false
		slider.value = _slider_value
	else:
		scroll.scroll_deadzone = 1 << 30
