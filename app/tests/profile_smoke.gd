extends SceneTree
## Headless checks of the rider's profile (R98): the rider settings without the trainer's setup
## (R403), the ride settings' Profile tab that changes the profile during a ride.
## Run: godot --headless --path app -s res://tests/profile_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_rider_settings()
	_calorie_profile()
	_auto_pause()
	_calorie_age_years()
	_ride_profile()
	if not _failed:
		print("PROFILE SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## The rider settings (R98): the rider's own figures under Rider, their choices under
## Preferences, and nothing of the trainer's, whose setup is shared by every rider on it (R403).
func _rider_settings() -> void:
	var dialog: ProfileDialog = ProfileDialog.new()
	root.add_child(dialog)
	var confirmed: Array[Dictionary] = []
	dialog.profile_confirmed.connect(
		func(
			_id: String,
			profile: Dictionary,
			_ride_hud: PackedStringArray,
			_workout_hud: PackedStringArray
		) -> void:
			confirmed.append(profile)
	)
	dialog.edit({"id": "r", "name": "R"}, PackedStringArray(["power"]))
	var form: ProfileForm = dialog.get("_form")
	var captions: PackedStringArray = _captions(form)
	_check(
		(
			captions.slice(0, 7)
			== PackedStringArray(
				["Rider", "Weight", "FTP", "Max heart rate", "Age", "Sex", "Calories"]
			)
		),
		"the rider's own figures first, under Rider: %s" % captions
	)
	_check(
		captions.find("Preferences") == 7 and captions[captions.size() - 1] == "Pause",
		"their choices under Preferences: %s" % captions
	)
	for gone: String in ["Trainer difficulty", "Drivetrain", "Chainring", "Cog", "Speed"]:
		_check(not gone in captions, "no %s: the trainer's own" % gone)
	dialog.confirmed.emit()
	var saved: Dictionary = confirmed[0]
	for gone: String in [
		"drivetrain", "chainring", "cog", "speed_from_gears", "default_difficulty_pct"
	]:
		_check(not saved.has(gone), "the profile carries no %s: %s" % [gone, saved])
	var voice: String = saved["voice"]
	_check(voice == "casual", "a rider hears the casual voice first (R124)")
	dialog.edit({"id": "r", "name": "R", "voice": "off"}, PackedStringArray(["power"]))
	dialog.confirmed.emit()
	voice = confirmed[1]["voice"]
	_check(voice == "off", "the voice is kept: %s" % confirmed[1])
	dialog.free()


## The form's captions and headings, in order.
static func _captions(form: ProfileForm) -> PackedStringArray:
	var captions: PackedStringArray = PackedStringArray()
	for i: int in range(0, form.get_child_count(), form.columns):
		var caption: Label = form.get_child(i) as Label
		if caption != null:
			captions.append(caption.text)
	return captions


## Optional calorie inputs round-trip through the form, Rust boundary and profile storage.
func _calorie_profile() -> void:
	var form: ProfileForm = ProfileForm.new()
	root.add_child(form)
	form.edit({})
	var initial: Dictionary = form.profile()
	var initial_age: int = initial["calorie_age"]
	_check(
		initial_age == 0 and str(initial["calorie_sex"]) == "", "optional demographics start unset"
	)
	_check(str(initial["calorie_effort"]) == "", "no assumed calories by default")
	form.edit(
		{"avatar": "male", "calorie_age": 40, "calorie_sex": "female", "calorie_effort": "hard"}
	)
	var edited: Dictionary = form.profile()
	var edited_age: int = edited["calorie_age"]
	_check(
		str(edited["calorie_sex"]) == "female" and str(edited["avatar"]) == "male",
		"sex independent of avatar"
	)
	_check(
		edited_age == 40 and str(edited["calorie_effort"]) == "hard",
		"calorie choices kept by the form"
	)
	var app: OrqwaApp = OrqwaApp.new()
	root.add_child(app)
	edited["name"] = "Calorie profile check"
	var previous: Dictionary = app.profile()
	var previous_id: String = previous["id"]
	var id: String = app.save_profile("", edited)
	var saved: Dictionary = app.profile()
	var saved_age: int = saved["calorie_age"]
	_check(not id.is_empty() and saved_age == 40, "age through Rust and storage")
	_check(
		str(saved["calorie_sex"]) == "female" and str(saved["calorie_effort"]) == "hard",
		"fallbacks through Rust and storage"
	)
	app.select_profile(previous_id)
	app.delete_profile(id)
	app.free()
	form.free()


## Pausing when the rider stops pedalling (R398): on for a new rider and one saved before, and
## turned off through the form, Rust and storage.
func _auto_pause() -> void:
	var form: ProfileForm = ProfileForm.new()
	root.add_child(form)
	form.edit({})
	var fresh: bool = form.profile()["auto_pause"]
	_check(fresh, "a new rider pauses as they stop pedalling")
	form.edit({"name": "From before"})
	var before: bool = form.profile()["auto_pause"]
	_check(before, "a rider saved before R398 too")
	form.edit({"auto_pause": false})
	var off: Dictionary = form.profile()
	var kept: bool = off["auto_pause"]
	_check(not kept, "the form keeps it off")
	var app: OrqwaApp = OrqwaApp.new()
	root.add_child(app)
	var previous_id: String = app.profile()["id"]
	off["name"] = "Pause by hand check"
	var id: String = app.save_profile("", off)
	var saved: bool = app.profile()["auto_pause"]
	_check(not saved, "off through Rust and storage")
	app.select_profile(previous_id)
	app.delete_profile(id)
	app.free()
	form.free()


## A form opened in an earlier year preserves its age until explicitly edited or cleared.
func _calorie_age_years() -> void:
	var year: int = OrqwaApp.calendar_year()
	var form: ProfileForm = ProfileForm.new()
	root.add_child(form)
	form.edit({"calorie_age": 40, "calorie_age_year": year - 1, "calorie_sex": "female"})
	var app: OrqwaApp = OrqwaApp.new()
	root.add_child(app)
	var previous_id: String = app.profile()["id"]
	var fields: Dictionary = form.profile()
	fields["name"] = "Annual age check"
	var id: String = app.save_profile("", fields)
	var age_now: int = app.profile()["calorie_age"]
	_check(age_now == 41, "an old age reference advances at New Year")
	var ftp: SpinBox = form.get("_ftp")
	ftp.value = 260.0
	app.save_profile(id, form.profile())
	age_now = app.profile()["calorie_age"]
	_check(age_now == 41, "an unrelated edit does not rebase the birth year")
	var age: SpinBox = form.get("_calorie_age")
	age.value = 39.0
	app.save_profile(id, form.profile())
	age_now = app.profile()["calorie_age"]
	_check(age_now == 39, "an explicit age edit is dated this year")
	var reopened: OrqwaApp = OrqwaApp.new()
	root.add_child(reopened)
	var age_reopened: int = reopened.profile()["calorie_age"]
	_check(age_reopened == 39, "the inferred birth year survives restart")
	reopened.free()
	form.edit({"calorie_age": 100, "calorie_age_year": year - 1})
	app.save_profile(id, form.profile())
	form.edit(app.profile())
	app.save_profile(id, form.profile())
	age_now = app.profile()["calorie_age"]
	_check(age_now == 101, "age stays visible beyond the heart-rate model's supported range")
	age.value = 0.0
	app.save_profile(id, form.profile())
	age_now = app.profile()["calorie_age"]
	_check(age_now == 0, "zero clears the birth year")
	app.select_profile(previous_id)
	app.delete_profile(id)
	app.free()
	form.free()


## The ride settings' Profile tab (R98) forwards the whole profile and its zones.
func _ride_profile() -> void:
	var dialog: RideSettingsDialog = RideSettingsDialog.new()
	root.add_child(dialog)
	var changes: Array[Dictionary] = []
	dialog.profile_changed.connect(func(profile: Dictionary) -> void: changes.append(profile))
	var tab: RideProfile = dialog.find_children("*", "RideProfile", true, false)[0]
	var rider: Dictionary = {"id": "r", "name": "R", "ftp_w": 250.0, "units": "metric"}
	tab.edit(rider)
	var form: ProfileForm = tab.get("_form")
	_check(changes.is_empty(), "nothing changed yet")
	_check(not "Trainer difficulty" in _captions(form), "the difficulty is the trainer's (R403)")
	var units: OptionButton = form.get("_units")
	units.select(1)
	units.item_selected.emit(1)
	var zones: ZonesEditor = tab.get("_zones")
	var first_bound: SpinBox = zones.find_children("*", "SpinBox", true, false)[0]
	first_bound.value = 60.0
	_check(changes.size() == 2, "each change reaches the ride: %s" % [changes])
	var last: Dictionary = changes[changes.size() - 1] if not changes.is_empty() else {}
	var power: PackedFloat64Array = last.get("power_zones_pct", PackedFloat64Array())
	var chosen_units: String = last.get("units", "")
	var rider_name: String = last.get("name", "")
	_check(chosen_units == "imperial" and rider_name == "R", "the whole profile: %s" % last)
	_check(power.size() == 6 and power[0] == 60.0, "with its zones: %s" % power)
	dialog.free()


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("PROFILE SMOKE TEST FAILED: " + what)
		_failed = true
