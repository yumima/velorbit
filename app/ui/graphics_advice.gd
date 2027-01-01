class_name GraphicsAdvice
extends ConfirmationDialog
## Suggests riding without the 3D world on a computer whose graphics are too weak for it (R426),
## once: either answer is kept as the setting.

## The rider answered: the ride can go on.
signal answered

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
	if not _orqwa.suggests_no_3d(adapter(), software()):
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


## The graphics card's name, as the renderer gives it.
static func adapter() -> String:
	return RenderingServer.get_video_adapter_name()


## Whether the processor draws instead of a graphics card.
static func software() -> bool:
	return RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU


## Whether a ride's frames tell how fast the graphics are: drawn at the preset as it is, on a
## screen and in a window that do not slow them down.
static func can_measure(orqwa: OrqwaApp, window: Window) -> bool:
	for option: String in orqwa.graphics_options():
		if orqwa.graphics_options()[option] != "auto":
			return false
	var hz: float = DisplayServer.screen_get_refresh_rate(window.current_screen)
	return window.has_focus() and (hz < 0.0 or hz >= 50.0)
