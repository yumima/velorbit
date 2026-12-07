extends SceneTree
## Captures Courses as the rider sees it (R346): My routes, the Public library and a library
## route's dialog, with the app's real catalogue and courses. Needs a display and a GPU.
## Run: godot --path app -s res://tests/library_screenshots.gd -- <out dir>

var _out: String = ""


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var args: PackedStringArray = OS.get_cmdline_user_args()
	_out = args[0] if args.size() > 0 else OS.get_user_data_dir()
	DirAccess.make_dir_recursive_absolute(_out)
	root.size = Vector2i(1600, 1000)
	var main: Control = (load("res://scenes/main.tscn") as PackedScene).instantiate() as Control
	root.add_child(main)
	await create_timer(1.0).timeout
	var app: OrqwaApp = main.get_node("Orqwa")
	var start: StartPage = main.get_node("StartPage")
	var courses: CoursesTab = start.get("_courses")
	var was_public: bool = app.courses_view().get("public", false)
	start._show_gallery()
	courses.show_public(false)
	await create_timer(0.6).timeout
	_save("courses-mine")
	courses.show_public(true)
	for _frame: int in 600:
		if app.has_route_library() and not app.route_library_busy():
			break
		await process_frame
	await create_timer(0.8).timeout
	_save("courses-library")
	var cards: Array = app.route_library({})["groups"][0]["courses"]
	var first: Dictionary = cards[0]
	var finder: LibraryFinder = courses.get("_library")
	finder.open(first)
	await create_timer(0.6).timeout
	_save("courses-library-route")
	app.set_courses_public(was_public)
	quit()


func _save(name: String) -> void:
	var path: String = _out.path_join(name + ".png")
	root.get_texture().get_image().save_png(path)
	print("saved ", path)
