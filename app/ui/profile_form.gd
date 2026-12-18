class_name ProfileForm
extends GridContainer
## A rider's figures and choices, the fields as `OrqwaApp.profile()` has them: under Rider their
## weight, FTP, maximum heart rate and what heart-rate calories need; under Preferences units,
## language, the rider on the bike, the ride map, the voice the ride's moments are told in
## (R124), the rides planned and pausing. The bike's weight and the rider's position on it are
## the bike's (R376); the drivetrain, the speed's source and the difficulty the trainer's
## (R403), under Devices. The rider settings and the ride settings' Profile tab (R98) both show
## it, so a rider is set up the same way before and during a ride.

## The rider changed a field; read them with `profile()`.
signal changed

const UNITS: Array[String] = ["metric", "imperial"]
## How the ride's minimap is drawn (R70).
const MAP_STYLES: Array[String] = ["coloured", "dark"]
## How the ride's moments are told (R124).
const VOICES: Array[String] = ["casual", "plain", "off"]
const CALORIE_SEXES: Array[String] = ["", "female", "male"]
const CALORIE_EFFORTS: Array[String] = ["", "easy", "moderate", "hard"]
## Interface languages: locale code and name in that language; "" follows the system.
const LANGUAGES: Array[Array] = [["", "System language"], ["en", "English"], ["de", "Deutsch"]]

var _rider_mass: SpinBox = _spin(30.0, 200.0, 0.5, " kg")
var _ftp: SpinBox = _spin(50.0, 600.0, 1.0, " W")
var _max_heart_rate: SpinBox = _spin(100.0, 230.0, 1.0, " bpm")
## Rides a week the rider plans (R124), 0 for none.
var _rides_per_week: SpinBox = _spin(0.0, 14.0, 1.0, "")
var _units: OptionButton = OptionButton.new()
var _language: OptionButton = OptionButton.new()
var _avatar: OptionButton = OptionButton.new()
var _map_style: OptionButton = OptionButton.new()
## Elevation profile plain or coloured by gradient (R242), plain unless chosen; a dropdown like
## the ride map's, so the rider settings stay alike.
var _gradient_colours: OptionButton = OptionButton.new()
## Whether a ride pauses when the rider stops pedalling and goes on when they pedal (R398).
var _pause: OptionButton = OptionButton.new()
var _voice: OptionButton = OptionButton.new()
var _calorie_age: SpinBox = _spin(0.0, 100.0, 1.0, "")
## Input metadata; the core infers a birth year without rebasing an unchanged open form.
var _calorie_age_year: int = 0
var _calorie_sex: OptionButton = OptionButton.new()
var _calorie_effort: OptionButton = OptionButton.new()


func _init() -> void:
	columns = 2
	add_theme_constant_override("h_separation", 24)
	add_theme_constant_override("v_separation", 12)
	_units.add_item(tr("Metric (km, kg)"))
	_units.add_item(tr("Imperial (mi, lb)"))
	# In the order of RiderAvatar.RIDERS.
	_avatar.add_item(tr("Female rider"))
	_avatar.add_item(tr("Male rider"))
	# In the order of MAP_STYLES.
	_map_style.add_item(tr("Colored"))
	_map_style.add_item(tr("Dark, like the course cards"))
	# Plain first: index 1 is the gradient colours.
	_gradient_colours.add_item(tr("Plain"))
	_gradient_colours.add_item(tr("By gradient: green down, yellow flat, red up"))
	# In the order of VOICES.
	_voice.add_item(tr("Casual and cheering"))
	_voice.add_item(tr("Plain facts"))
	_voice.add_item(tr("Off"))
	_voice.tooltip_text = tr(
		"How velo^orbit tells you of climbs topped, milestones and records during the ride"
	)
	_rides_per_week.tooltip_text = tr(
		"The ride's summary counts your rides this week against it; 0 if you plan no number"
	)
	_pause.add_item(tr("When you stop pedalling"))
	_pause.add_item(tr("Only when you pause"))
	_pause.tooltip_text = tr(
		"Pauses a few seconds after you stop pedalling, not on descents, and rides on as you pedal"
	)
	_calorie_age.tooltip_text = tr(
		"Optional age for heart-rate calories (18–100). Increases each New Year. 0 means not set."
	)
	_calorie_sex.add_item(tr("Not set"))
	_calorie_sex.add_item(tr("Female"))
	_calorie_sex.add_item(tr("Male"))
	_calorie_sex.tooltip_text = tr(
		"Optional. For heart-rate calories and the power profile in Analysis, not for your avatar."
	)
	_calorie_effort.add_item(tr("No estimate"))
	_calorie_effort.add_item(tr("Easy effort"))
	_calorie_effort.add_item(tr("Moderate effort"))
	_calorie_effort.add_item(tr("Hard effort"))
	_calorie_effort.tooltip_text = tr(
		"Rough estimate without power or usable heart rate. Counts time even without pedalling."
	)
	# Language names stay in their own language; only "System language" is translated.
	_language.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	for language: Array in LANGUAGES:
		var code: String = language[0]
		var language_name: String = language[1]
		_language.add_item(tr(language_name) if code.is_empty() else language_name)
	# i18n-begin
	for row: Array in [
		["Rider", null],
		["Weight", _rider_mass],
		["FTP", _ftp],
		["Max heart rate", _max_heart_rate],
		["Age", _calorie_age],
		["Sex", _calorie_sex],
		["Calories", _calorie_effort],
		["Preferences", null],
		["Units", _units],
		["Language", _language],
		["Rider on the bike", _avatar],
		["Ride map", _map_style],
		["Elevation colors", _gradient_colours],
		["Voice", _voice],
		["Rides planned per week", _rides_per_week],
		["Pause", _pause],
	]:
		# i18n-end
		if row[1] == null:
			var heading: String = row[0]
			_heading(heading)
			continue
		var caption: Label = Label.new()
		caption.text = row[0]
		var field: Control = row[1]
		if field in [_calorie_age, _calorie_sex, _calorie_effort]:
			caption.tooltip_text = field.tooltip_text
			caption.mouse_filter = Control.MOUSE_FILTER_PASS
		# The fields grow with the dialog rather than staying fixed in the middle (R53).
		field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		add_child(caption)
		add_child(field)
		if field == _calorie_age:
			_calorie_age.value_changed.connect(_on_calorie_age_changed)
		elif field is SpinBox:
			(field as SpinBox).value_changed.connect(func(_value: float) -> void: changed.emit())
		else:
			(field as OptionButton).item_selected.connect(func(_index: int) -> void: changed.emit())


## Shows `profile` (shaped like `OrqwaApp.profile()`; a new rider's if it has no fields)
## without emitting `changed`.
func edit(profile: Dictionary) -> void:
	_calorie_age_year = profile.get("calorie_age_year", OrqwaApp.calendar_year())
	for field: Array in [
		[_rider_mass, "rider_mass_kg", 75.0],
		[_ftp, "ftp_w", 200.0],
		[_max_heart_rate, "max_heart_rate_bpm", 185.0],
		[_rides_per_week, "rides_per_week", 0.0],
		[_calorie_age, "calorie_age", 0.0],
	]:
		var spin: SpinBox = field[0]
		var value: float = profile.get(field[1], field[2])
		if spin == _calorie_age:
			spin.max_value = maxf(100.0, value)
		spin.set_value_no_signal(value)
	_units.select(maxi(UNITS.find(profile.get("units", "metric")), 0))
	_language.select(0)
	for i: int in range(LANGUAGES.size()):
		if LANGUAGES[i][0] == profile.get("language", ""):
			_language.select(i)
	var avatar: String = profile.get("avatar", RiderAvatar.RIDERS[0])
	_avatar.select(maxi(RiderAvatar.RIDERS.find(avatar), 0))
	_map_style.select(maxi(MAP_STYLES.find(profile.get("map_style", "coloured")), 0))
	var gradient: bool = profile.get("gradient_colours", false)
	_gradient_colours.select(1 if gradient else 0)
	_voice.select(maxi(VOICES.find(profile.get("voice", "casual")), 0))
	_calorie_sex.select(maxi(CALORIE_SEXES.find(profile.get("calorie_sex", "")), 0))
	_calorie_effort.select(maxi(CALORIE_EFFORTS.find(profile.get("calorie_effort", "")), 0))
	_pause.select(0 if profile.get("auto_pause", true) else 1)


## The fields as `OrqwaApp.profile()` has them.
func profile() -> Dictionary:
	return {
		"rider_mass_kg": _rider_mass.value,
		"ftp_w": _ftp.value,
		"max_heart_rate_bpm": _max_heart_rate.value,
		"units": UNITS[_units.selected],
		"language": LANGUAGES[_language.selected][0],
		"avatar": RiderAvatar.RIDERS[_avatar.selected],
		"map_style": MAP_STYLES[_map_style.selected],
		"gradient_colours": _gradient_colours.selected == 1,
		"voice": VOICES[_voice.selected],
		"rides_per_week": roundi(_rides_per_week.value),
		"auto_pause": _pause.selected == 0,
		"calorie_age": roundi(_calorie_age.value),
		"calorie_age_year": _calorie_age_year,
		"calorie_sex": CALORIE_SEXES[_calorie_sex.selected],
		"calorie_effort": CALORIE_EFFORTS[_calorie_effort.selected],
	}


func ftp() -> float:
	return _ftp.value


func _on_calorie_age_changed(_age: float) -> void:
	_calorie_age_year = OrqwaApp.calendar_year()
	changed.emit()


func max_heart_rate() -> float:
	return _max_heart_rate.value


## Whether the rider has chosen miles and pounds.
func imperial() -> bool:
	return UNITS[_units.selected] == "imperial"


## A heading over the fields after it, `text` translated as it shows; a gap above all but
## the first.
func _heading(text: String) -> void:
	var heading: Label = Label.new()
	heading.text = text
	heading.add_theme_font_size_override("font_size", 18)
	if get_child_count() > 0:
		heading.custom_minimum_size.y = 44.0
		heading.vertical_alignment = VERTICAL_ALIGNMENT_BOTTOM
	add_child(heading)
	add_child(Control.new())


static func _spin(low: float, high: float, step: float, suffix: String) -> SpinBox:
	var spin: SpinBox = SpinBox.new()
	spin.min_value = low
	spin.max_value = high
	spin.step = step
	spin.suffix = suffix
	return spin
