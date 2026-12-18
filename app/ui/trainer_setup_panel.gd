class_name TrainerSetupPanel
extends VBoxContainer
## How the trainer is set up (R403), beside its drawing under Devices: shared by every rider on
## it, so it lives with the trainer, not in a rider's profile. Its drivetrain, the real gear on
## a single cog until riding or calibrating measures it, where the speed comes from and, on power,
## the difficulty; each change applies at once, to a ride under way too. Under them the mass
## calibrating found the brake to climb for, beyond the real gear it measured, and how far the
## brake trim corrects the trainer (R374, R405). The Calibrate button says whether it is
## calibrated.

## As tall as a field, so a caption reads level with its field's text.
const ROW_HEIGHT: float = 40.0

## A trim this close to none says nothing worth reading.
const TRIM_SHOWN_FROM: float = 0.02
## The drivetrains in the order offered.
const DRIVETRAINS: Array[String] = ["single_cog", "cassette"]
## Where the speed comes from, in the order offered: the default first.
const SPEEDS: Array[String] = ["cadence_and_gear", "power"]

var _orqwa: OrqwaApp
var _heading: Label = Label.new()
var _drivetrain: OptionButton = OptionButton.new()
## The real gear: what measuring found, else the teeth to start from on a single cog.
var _rollout: Label = Label.new()
var _teeth: HBoxContainer = HBoxContainer.new()
var _chainring: SpinBox = _spin(20.0, 60.0, 1.0, " T")
var _cog: SpinBox = _spin(9.0, 36.0, 1.0, " T")
var _teeth_note: Label = Label.new()
var _speed: OptionButton = OptionButton.new()
var _difficulty: SpinBox = _spin(0.0, 100.0, 5.0, " %")
var _calibration: Label = Label.new()
var _trim: Label = Label.new()
## Each row's caption and field, by what it sets.
var _rows: Dictionary[String, Array] = {}
## The setup shown, as `OrqwaApp.trainer_setup()` gave it.
var _setup: Dictionary = {}
var _connected: bool = false


func _init() -> void:
	add_theme_constant_override("separation", 12)
	_heading.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_heading.add_theme_font_size_override("font_size", 18)
	_heading.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	add_child(_heading)
	var grid: GridContainer = GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 16)
	grid.add_theme_constant_override("v_separation", 10)
	# In the order of DRIVETRAINS.
	_drivetrain.add_item(tr("Single cog: virtual gears"))
	_drivetrain.add_item(tr("Cassette: shift on the bike"))
	_drivetrain.tooltip_text = tr(
		"On a single cog, velo^orbit shifts your bike's gears: ↑ and ↓, Page Up and Page Down the front"
	)
	_rollout.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_rollout.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_chainring.tooltip_text = tr("Chainring")
	_cog.tooltip_text = tr("Cog")
	_teeth.add_theme_constant_override("separation", 6)
	_teeth.add_child(_chainring)
	var times: Label = Label.new()
	times.text = "×"
	times.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_teeth.add_child(times)
	_teeth.add_child(_cog)
	_teeth_note.text = tr("Measured in your first minute of steady pedalling")
	_teeth_note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_teeth_note.add_theme_color_override("font_color", UiTheme.MUTED)
	var gear: VBoxContainer = VBoxContainer.new()
	gear.add_theme_constant_override("separation", 4)
	gear.add_child(_rollout)
	gear.add_child(_teeth)
	gear.add_child(_teeth_note)
	# In the order of SPEEDS.
	_speed.add_item(tr("From cadence and gear"))
	_speed.add_item(tr("From power, as on the road"))
	# gdlint: disable=max-line-length
	_speed.tooltip_text = tr(
		"Cadence and gear: your legs drive the bike through the gear, as on a bike. Power: your watts over the road."
	)
	# gdlint: enable=max-line-length
	_difficulty.tooltip_text = tr("Share of a climb the trainer brakes")
	# i18n-begin
	var rows: Array[Array] = [
		["drivetrain", "Drivetrain", _drivetrain],
		["gear", "Real gear", gear],
		["speed", "Speed", _speed],
		["difficulty", "Difficulty", _difficulty],
	]
	# i18n-end
	for row: Array in rows:
		var caption: Label = Label.new()
		caption.text = row[1]
		var field: Control = row[2]
		caption.tooltip_text = field.tooltip_text
		caption.mouse_filter = Control.MOUSE_FILTER_PASS
		caption.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		caption.custom_minimum_size.y = ROW_HEIGHT
		caption.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		# A number keeps a number's width, as the teeth do; a choice takes the row.
		field.size_flags_horizontal = (
			Control.SIZE_SHRINK_BEGIN if field is SpinBox else Control.SIZE_EXPAND_FILL
		)
		if field is OptionButton:
			UiTheme.narrowable(field as OptionButton)
			field.custom_minimum_size.x = 140.0
		grid.add_child(caption)
		grid.add_child(field)
		var key: String = row[0]
		_rows[key] = [caption, field]
	add_child(grid)
	for note: Label in [_calibration, _trim]:
		note.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		note.add_theme_color_override("font_color", UiTheme.MUTED)
		add_child(note)
	_drivetrain.item_selected.connect(func(_index: int) -> void: _apply())
	_speed.item_selected.connect(func(_index: int) -> void: _apply())
	for spin: SpinBox in [_chainring, _cog, _difficulty]:
		spin.value_changed.connect(func(_value: float) -> void: _apply())
	_show()


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	refresh(false)


## Reads the setup again from the core, as the trainer that is `connected` (or the one ridden
## last) has it, and what calibrating it found.
func refresh(connected: bool) -> void:
	_connected = connected
	_setup = _orqwa.trainer_setup() if _orqwa != null else {}
	_show()


## The setup as shown, shaped like `OrqwaApp.trainer_setup()`.
func setup() -> Dictionary:
	return _setup.duplicate()


## What a change of difficulty during a ride says; `held` while speed comes from cadence and
## gear, when the trainer brakes the whole road whatever the difficulty (R382).
static func difficulty_toast(difficulty: float, held: bool) -> String:
	if held:
		var held_text: String = TranslationServer.translate(
			"Trainer difficulty: %d %%, the whole road while speed comes from cadence and gear"
		)
		return held_text % roundi(difficulty)
	var text: String = TranslationServer.translate("Trainer difficulty: %d %%")
	return text % roundi(difficulty)


## What calibrating found beyond the real gear, "" when it found nothing more: `calibration` as
## `OrqwaApp.trainer_calibration()` has it, empty when not calibrated.
static func calibration_text(calibration: Dictionary) -> String:
	var mass: Variant = calibration.get("mass_kg")
	if mass == null:
		return ""
	var kilograms: float = mass
	return TranslationServer.translate("Calibrated to brake climbs for %d kg") % roundi(kilograms)


## What the brake trim says, "" while it barely trims: `trim` is the factor, 1 for none.
static func trim_text(trim: float) -> String:
	if absf(trim - 1.0) <= TRIM_SHOWN_FROM:
		return ""
	var text: String = TranslationServer.translate(
		"Brake trimmed by %+d %% to match the road; calibrating measures it exactly"
	)
	return text % roundi((trim - 1.0) * 100.0)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_show()


## Fills the fields from the setup shown, without applying them again.
func _show() -> void:
	var trainer: String = _setup.get("trainer", "")
	# The fake trainer's name is the core's; the rider reads it as the list does, translated.
	var shown: String = tr("Fake trainer") if trainer == DevicesTab.FAKE_TRAINER_NAME else trainer
	_heading.text = tr("Trainer setup: %s") % shown if not trainer.is_empty() else ""
	_heading.visible = not trainer.is_empty()
	var cassette: bool = _setup.get("drivetrain", "single_cog") == "cassette"
	_drivetrain.select(DRIVETRAINS.find("cassette" if cassette else "single_cog"))
	var chainring: float = _setup.get("chainring", 50)
	var cog: float = _setup.get("cog", 14)
	_chainring.set_value_no_signal(chainring)
	_cog.set_value_no_signal(cog)
	var rollout: Variant = _setup.get("rollout_m")
	var measured: bool = rollout != null
	if measured:
		var meters: float = rollout
		var learned: bool = _setup.get("rollout_source", "") == "learned"
		var line: String = (
			tr("%.2f m a turn, learned while riding")
			if learned
			else tr("%.2f m a turn, calibrated")
		)
		_rollout.text = line % meters
	_rollout.visible = measured
	_teeth.visible = not measured
	_teeth_note.visible = not measured
	for control: Control in _rows["gear"]:
		control.visible = not cassette
	var power: bool = _setup.get("speed", "cadence_and_gear") == "power"
	_speed.select(SPEEDS.find("power" if power else "cadence_and_gear"))
	var difficulty: float = _setup.get("difficulty_pct", 100.0)
	_difficulty.set_value_no_signal(difficulty)
	for control: Control in _rows["difficulty"]:
		control.visible = power
	_calibration.text = (
		calibration_text(_orqwa.trainer_calibration()) if _connected and _orqwa != null else ""
	)
	_calibration.visible = not _calibration.text.is_empty()
	var trim: float = _setup.get("trim", 1.0)
	_trim.text = trim_text(trim)
	_trim.visible = not _trim.text.is_empty()


## Sets the trainer up as the fields say, at once; what measuring found stays.
func _apply() -> void:
	if _orqwa == null:
		return
	var wanted: Dictionary = {
		"drivetrain": DRIVETRAINS[maxi(_drivetrain.selected, 0)],
		# As numbers with a point: the core reads the teeth as such.
		"chainring": _chainring.value,
		"cog": _cog.value,
		"speed": SPEEDS[maxi(_speed.selected, 0)],
		"difficulty_pct": _difficulty.value,
	}
	_orqwa.set_trainer_setup(wanted)
	refresh(_connected)


static func _spin(low: float, high: float, step: float, suffix: String) -> SpinBox:
	var spin: SpinBox = SpinBox.new()
	spin.min_value = low
	spin.max_value = high
	spin.step = step
	spin.suffix = suffix
	return spin
