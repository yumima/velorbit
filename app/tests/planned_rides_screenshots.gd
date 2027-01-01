extends SceneTree
## Pictures of group rides planned ahead (R425): the list, scheduling one and its lobby. With
## `LIGHT=1` in the light appearance; `SCREENSHOT_DIR` says where to.
const MAIN_SCENE: PackedScene = preload("res://scenes/main.tscn")


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	UiTheme.use_light(OS.get_environment("LIGHT") == "1")
	var main: Control = MAIN_SCENE.instantiate()
	root.add_child(main)
	var app: OrqwaApp = main.get_node("Orqwa")
	var start: StartPage = main.get_node("StartPage")
	var card: PlannedRidesCard = start._planned
	await process_frame
	var workouts: Array = app.workouts()
	var course: String = app.courses()[0]["path"]
	var now: int = roundi(Time.get_unix_time_from_system())
	var evening: int = now - now % 86400 + 19 * 3600
	for plan: Array in [
		[evening + 2 * 86400, "Gurtenstrasse", course, ""],
		[evening + 9 * 86400, workouts[1]["name"], "", workouts[1]["id"]],
	]:
		app.plan_group_ride(
			"",
			{
				"start_unix": plan[0],
				"activity": plan[1],
				"course": plan[2],
				"workout": plan[3],
				"mode": "home"
			}
		)
	start.show_group_lobby()
	await create_timer(0.8).timeout
	for locale: String in ["en", "de"]:
		TranslationServer.set_locale(locale)
		_sample(card, evening)
		await _save("planned-list-" + locale)
		start._group_page.scroll_vertical = 10000
		await _save("planned-list-end-" + locale)
		start._group_page.scroll_vertical = 0
		card._dialog.ask({})
		card._dialog._picker._course.select(1)
		card._dialog._picker._browse()
		await _save("planned-dialog-" + locale)
		card._dialog.hide()
		var first: Dictionary = card._rides[0]
		card._ask_cancel(first)
		await _save("planned-cancel-" + locale)
		card._confirm.hide()
	card.set_process(true)
	TranslationServer.set_locale("en")
	var due: Dictionary = {
		"start_unix": now + 760, "activity": "Gurtenstrasse", "course": course, "mode": "home"
	}
	app.plan_group_ride("", due)
	var until: int = Time.get_ticks_msec() + 60000
	while Time.get_ticks_msec() < until and not app.group_status().get("prepared", false):
		await process_frame
	for locale: String in ["en", "de"]:
		TranslationServer.set_locale(locale)
		start._group.refresh()
		await _save("planned-lobby-" + locale)
	app.group_leave()
	main.free()
	quit()


## The rider's own rides with answers, and a friend's, as the core would list them.
func _sample(card: PlannedRidesCard, evening: int) -> void:
	card.refresh()
	# Kept as set here while the picture is taken.
	card.set_process(false)
	var first: Dictionary = card._rides[0]
	first["riders"] = [
		{"name": "Anna", "going": "yes"},
		{"name": "Ben", "going": "yes"},
		{"name": "Cleo", "going": "no"},
	]
	var friend: Dictionary = first.duplicate()
	friend["id"] = "friend"
	friend["organizing"] = false
	friend["organizer"] = "Anna"
	friend["activity"] = "Col du Galibier · Sweet spot 3 × 12"
	friend["start_unix"] = evening + 3 * 86400
	friend["left_s"] = 3 * 86400.0
	friend["riders"] = [{"name": "Ben", "going": "yes"}]
	friend["going"] = ""
	card._rides.insert(1, friend)
	card._build()
	for ride: Dictionary in card._rides:
		var id: String = ride["id"]
		card._left[id].text = card._when(ride)


func _save(name: String) -> void:
	await create_timer(0.5).timeout
	var out: String = OS.get_environment("SCREENSHOT_DIR")
	root.get_texture().get_image().save_png(out.path_join(name + ".png"))
