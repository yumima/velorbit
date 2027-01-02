class_name GraphicsAdvice
extends ConfirmationDialog
## Suggests riding without the 3D world on a computer whose graphics are too weak for it (R426),
## once: either answer is kept as the setting. Tablets and phones are not asked: they ride without
## it until the rider turns it on (R433).

## The rider answered: the ride can go on.
signal answered

## Whether weak graphics leave 3D out without asking.
static var skips: bool = OS.has_feature("android")

var _orqwa: OrqwaApp


func _init() -> void:
	title = tr("Ride without 3D?")
	dialog_autowrap = true
	ok_button_text = tr("Ride without 3D")
	cancel_button_text = tr("Keep 3D")
	exclusive = true
	confirmed.connect(_answer.bind(false))
	canceled.connect(_answer.bind(true))


func _ready() -> void:
	theme = UiTheme.build()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa


## Asks if there is something to suggest; whether it does, and `answered` follows.
func ask() -> bool:
	if skips or not _orqwa.suggests_no_3d(adapter(), software()):
		return false
	# Joined texts are not translated by themselves, and the rider may have changed since.
	dialog_text = (
		tr("This device's graphics look too weak for a smooth 3D ride.")
		+ " "
		+ tr("Ride with the map, elevation, power and heart rate instead?")
		+ "\n\n"
		+ tr("You can change this in Settings → Graphics.")
	)
	UiScale.popup(self, Vector2i(520, 170))
	return true


func _answer(keep: bool) -> void:
	_orqwa.set_draw_3d(keep)
	answered.emit()


## Settles whether the next rides leave 3D out unasked, before any world is built for them (R433).
static func settle(orqwa: OrqwaApp) -> void:
	if skips:
		orqwa.skip_weak_3d(adapter(), software())


## What to tell a rider starting a ride on weak graphics, or nothing. [method told] follows
## once it shows.
static func at_start(orqwa: OrqwaApp) -> String:
	if not orqwa.suggests_no_3d(adapter(), software()):
		return ""
	if orqwa.draw_3d():
		return _runs_slowly()
	return TranslationServer.translate(
		"3D is off, as this device's graphics look too weak. Settings → Graphics turns it on."
	)


## The rider has seen that 3D is left out: it is kept as the setting, and not told again.
static func told(orqwa: OrqwaApp) -> void:
	if not orqwa.draw_3d():
		orqwa.set_draw_3d(false)


## Notes that a ride's frames took `seconds` at the lowest quality. What to tell the rider if that
## is too slow, or nothing; where nobody is asked, `view` leaves 3D out at once (R433).
static func measured(orqwa: OrqwaApp, seconds: float, view: RideFlatView) -> String:
	if not orqwa.note_graphics_speed(adapter(), seconds):
		return ""
	if not skips or not orqwa.suggests_no_3d(adapter(), software()):
		return _runs_slowly()
	view.skip()
	return TranslationServer.translate(
		"3D ran slowly here, so it is off. Tap 3D OFF to bring it back."
	)


static func _runs_slowly() -> String:
	return TranslationServer.translate(
		"3D runs slowly here: turn it off at the lower right for a smoother ride."
	)


## The graphics card's name, as the renderer gives it.
static func adapter() -> String:
	return RenderingServer.get_video_adapter_name()


## Whether the processor draws instead of a graphics card, or an Android device has no working
## Vulkan and fell back to OpenGL: too old for the 3D world.
static func software() -> bool:
	if OS.has_feature("android") and RenderingServer.get_current_rendering_method() != "mobile":
		return true
	return RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU


## Whether a ride's frames tell how fast the graphics are: drawn at the preset as it is, on a
## screen and in a window that do not slow them down.
static func can_measure(orqwa: OrqwaApp, window: Window) -> bool:
	for option: String in orqwa.graphics_options():
		if orqwa.graphics_options()[option] != "auto":
			return false
	var hz: float = DisplayServer.screen_get_refresh_rate(window.current_screen)
	return window.has_focus() and (hz < 0.0 or hz >= 50.0)
