class_name TrainerCalibrationDialog
extends AcceptDialog
# gdlint: disable=max-line-length
## Calibrating the trainer (R374): about a minute of steady pedalling, on the flat and then up a
## gentle climb, measures how far the trainer rolls per pedal turn and the weight it brakes
## climbs for. The core does the measuring; this shows where it is and what it found.

## The calibration finished or was closed; the devices screen shows the new result.
signal closed

const STEPS: Dictionary[String, Array] = {
	# i18n-begin
	"flat":
	[
		"Step 1 of 2: on the flat",
		"Pedal steadily at your usual cadence and don't shift. The trainer measures how far it rolls with each pedal turn.",
	],
	"climb":
	[
		"Step 2 of 2: a gentle climb",
		"Keep pedalling steadily. The trainer rises to 2 % to show which rider weight it brakes climbs for.",
	],
	# i18n-end
}
const PROBLEMS: Dictionary[String, String] = {
	# i18n-begin
	"no_speed": "The trainer reports no speed, so it cannot be calibrated.",
	"unsteady":
	"The readings varied too much. Keep the same gear and a steady cadence, then try again.",
	"no_cadence":
	"No cadence comes from the trainer or a sensor. Connect a cadence sensor or power meter, then try again.",
	"implausible":
	"The trainer's speed doesn't match a real gear. Check that the chain is on the cog, then try again.",
}
# i18n-end

var _orqwa: OrqwaApp
var _heading: Label = Label.new()
var _text: Label = Label.new()
var _progress: ProgressBar = ProgressBar.new()
var _reading: Label = Label.new()
var _again: Button


func _init() -> void:
	title = tr("Calibrate trainer")
	min_size = Vector2i(560, 0)
	var box: VBoxContainer = VBoxContainer.new()
	box.add_theme_constant_override("separation", 12)
	_heading.add_theme_font_size_override("font_size", 18)
	box.add_child(_heading)
	_text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_text.custom_minimum_size = Vector2(520, 0)
	box.add_child(_text)
	_progress.max_value = 1.0
	_progress.step = 0.001
	_progress.show_percentage = false
	_progress.custom_minimum_size = Vector2(0, 10)
	box.add_child(_progress)
	_reading.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_reading.add_theme_color_override("font_color", UiTheme.MUTED)
	box.add_child(_reading)
	add_child(box)
	_again = add_button(tr("Try again"), true, "again")
	custom_action.connect(_on_action)
	confirmed.connect(_close)
	canceled.connect(_close)


func _ready() -> void:
	# Godot turns processing on as the dialog enters the tree; it runs only while calibrating.
	set_process(false)


## Starts calibrating the connected trainer and shows how it goes; tells why if it cannot start.
func calibrate(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_start()
	popup_centered()


func _start() -> void:
	if not _orqwa.start_trainer_calibration():
		_heading.text = tr("Not now")
		_text.text = tr("Connect the trainer first, and calibrate it outside a ride.")
		_show_finished(false)
		return
	_show(_orqwa.trainer_calibration_state())
	set_process(true)


func _process(_delta: float) -> void:
	_show(_orqwa.trainer_calibration_state())


func _show(state: Dictionary) -> void:
	var step: String = state.get("step", "")
	match step:
		"flat", "climb":
			var words: Array = STEPS[step]
			var heading: String = words[0]
			var instruction: String = words[1]
			_heading.text = tr(heading)
			var pedalling: bool = state.get("pedalling", false)
			_text.text = tr(instruction) if pedalling else tr("Start pedalling to go on.")
			_progress.value = state.get("progress", 0.0)
			_progress.show()
			_reading.text = _readings(state)
			ok_button_text = tr("Cancel")
			_again.hide()
		"done":
			set_process(false)
			var kept: bool = state.get("kept", false)
			_heading.text = tr("Trainer calibrated") if kept else tr("Not calibrated")
			_text.text = (
				result_text(state)
				if kept
				else tr(
					"The result could not be saved. Check that the disk has room, then try again."
				)
			)
			_show_finished(kept)
		"failed":
			set_process(false)
			_heading.text = tr("Not calibrated")
			var problem: String = PROBLEMS.get(state.get("problem", ""), PROBLEMS["unsteady"])
			_text.text = tr(problem)
			_show_finished(false)
		_:
			# Ended elsewhere: a ride or workout took the trainer.
			set_process(false)
			hide()
			closed.emit()


func _show_finished(done: bool) -> void:
	_progress.visible = done
	_progress.value = 1.0
	_reading.text = ""
	ok_button_text = tr("Done") if done else tr("Close")
	_again.visible = not done and _orqwa != null and _orqwa.trainer_connected()


## Whether the trainer is calibrated, in a line under Devices: `calibration` as
## `OrqwaApp.trainer_calibration()` has it, empty when not calibrated.
static func status_text(calibration: Dictionary) -> String:
	if calibration.is_empty():
		return TranslationServer.translate(
			"Not calibrated: gears follow your profile's drivetrain. The gauge calibrates it."
		)
	var rollout: float = calibration["rollout_m"]
	var text: String = (
		TranslationServer.translate("Trainer calibrated: %.2f m with each pedal turn") % rollout
	)
	var mass: Variant = calibration.get("mass_kg")
	if mass != null:
		var kilograms: float = mass
		text += " · " + TranslationServer.translate("brakes climbs for %d kg") % roundi(kilograms)
	return text


## What a calibration measured, in words: `calibration` as `OrqwaApp.trainer_calibration()`
## has it.
static func result_text(calibration: Dictionary) -> String:
	var rollout: float = calibration.get("rollout_m", 0.0)
	var ratio: float = calibration.get("ratio", 0.0)
	# i18n-begin
	var rolls_text: String = "It rolls %.2f m with each pedal turn, a %.2f : 1 gear on a road wheel. Virtual gears now start from it."
	# i18n-end
	var rolls: String = TranslationServer.translate(rolls_text)
	var lines: PackedStringArray = PackedStringArray([rolls % [rollout, ratio]])
	var mass: Variant = calibration.get("mass_kg")
	if mass == null:
		lines.append(
			TranslationServer.translate(
				"It didn't show a rider weight it brakes climbs for, so climbs are sent as before."
			)
		)
		return "\n\n".join(lines)
	var kilograms: float = mass
	var climbs: String = TranslationServer.translate(
		"It brakes climbs for a %d kg rider and bike; Velorbit now sends climbs for your weight."
	)
	lines.append(climbs % roundi(kilograms))
	return "\n\n".join(lines)


func _readings(state: Dictionary) -> String:
	var parts: PackedStringArray = PackedStringArray()
	if state.get("power") != null:
		var power: float = state["power"]
		parts.append(tr("%d W") % roundi(power))
	if state.get("cadence") != null:
		var cadence: float = state["cadence"]
		parts.append(tr("%d rpm") % roundi(cadence))
	return " · ".join(parts)


func _on_action(action: StringName) -> void:
	if action == &"again":
		_orqwa.close_trainer_calibration()
		_start()


func _close() -> void:
	set_process(false)
	if _orqwa != null:
		_orqwa.close_trainer_calibration()
	closed.emit()
