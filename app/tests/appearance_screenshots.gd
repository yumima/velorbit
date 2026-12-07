extends SceneTree
## Captures every start-page tab, a course and Settings in the dark or light appearance (R348),
## with the app's real data, to review the palette. Needs a display and a GPU.
## Run: godot --path app -s res://tests/appearance_screenshots.gd -- <out dir> dark|light

var _out: String = ""
var _mode: String = ""


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var args: PackedStringArray = OS.get_cmdline_user_args()
	_out = args[0] if args.size() > 0 else OS.get_user_data_dir()
	_mode = args[1] if args.size() > 1 else "dark"
	DirAccess.make_dir_recursive_absolute(_out)
	# Before any screen is built, which is when the app reads the rider's choice too.
	UiTheme.use_light(_mode == "light")
	root.size = Vector2i(1600, 1000)
	var main: Control = (load("res://scenes/main.tscn") as PackedScene).instantiate() as Control
	root.add_child(main)
	await create_timer(1.0).timeout
	var start: StartPage = main.get_node("StartPage")
	start._show_gallery()
	var tabs: TabBar = start.get("_tab_bar")
	for tab: int in StartPage.Tab.values():
		tabs.current_tab = tab
		await create_timer(0.8).timeout
		var tab_name: String = StartPage.Tab.keys()[tab]
		_save("tab-" + tab_name.to_lower())
	tabs.current_tab = StartPage.Tab.COURSES
	var settings: SettingsDialog = start.get("_settings")
	settings.open()
	await create_timer(0.6).timeout
	_save("settings")
	settings.hide()
	# The ride's figures, over a workout with the fake trainer; discarded, not recorded.
	var app: OrqwaApp = main.get_node("Orqwa")
	var workout: Dictionary = {"kind": "power", "power_w": 180.0}
	app.connect_fake_trainer(180.0, 90.0)
	app.start_workout(workout, false, false)
	start.ride_started.emit({"workout": workout})
	await create_timer(4.0).timeout
	_save("ride-workout")
	app.set_paused(true)
	app.abort_ride()
	quit()


func _save(name: String) -> void:
	var path: String = _out.path_join("%s-%s.png" % [_mode, name])
	root.get_texture().get_image().save_png(path)
	print("saved ", path)
