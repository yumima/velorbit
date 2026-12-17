extends SceneTree
## Captures the Analysis tab section by section in the dark or light appearance, from the rides
## in the data directory (`orqwa-cli sample-rides`), without building a world.
## Run: godot --path app -s res://tests/analysis_screenshots.gd -- <out dir> dark|light [en|de]
## [watts|kg] [ride in the history, from 0]

const MAIN_SCENE: String = "res://scenes/main.tscn"


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var args: PackedStringArray = OS.get_cmdline_user_args()
	var out: String = args[0]
	var mode: String = args[1]
	UiTheme.use_light(mode == "light")
	var main: Control = (load(MAIN_SCENE) as PackedScene).instantiate()
	root.add_child(main)
	await create_timer(1.0).timeout
	if args.size() > 2:
		TranslationServer.set_locale(args[2])
	var start: StartPage = main.get_node("StartPage")
	var tabs: TabContainer = start.get("_tabs")
	tabs.current_tab = StartPage.Tab.ANALYSIS
	var analysis: AnalysisTab = start.get("_analysis")
	var compare: OptionButton = analysis.get("_compare")
	compare.select(1)
	# Long enough for the efforts of several durations the model needs.
	var period: OptionButton = analysis.get("_period")
	period.select(1)
	var per_kg: CheckBox = analysis.get("_per_kg")
	per_kg.set_pressed_no_signal(args.size() > 3 and args[3] == "kg")
	var metric: OptionButton = analysis.get("_weekly_metric")
	metric.select(5)
	analysis.refresh()
	var chart: PowerCurveChart = analysis.get("_chart")
	chart.set("_hover_s", 300.0)
	await create_timer(0.5).timeout
	var figures: CurveFigures = analysis.get("_figures")
	for i: int in range(figures.spans().size()):
		var span: Vector2 = figures.spans()[i]
		var seconds: int = AnalysisTab.KEY_DURATIONS[i]
		var off: float = figures.global_position.x + span.x + span.y / 2.0
		off -= chart.global_position.x + chart.axis_x(seconds, chart.size.x)
		print("%d s: figure %.1f px off its mark" % [seconds, off])
	var scroll: ScrollContainer = analysis.get("_scroll")
	var content: Control = analysis.get("_content")
	root.get_texture().get_image().save_png(out.path_join("analysis-%s-top.png" % mode))
	for card: Control in content.get_children():
		if not card.visible:
			continue
		scroll.scroll_vertical = int(content.position.y + card.position.y)
		await create_timer(0.4).timeout
		var file: String = "analysis-%s-%d.png" % [mode, card.get_index()]
		root.get_texture().get_image().save_png(out.path_join(file))
		print("saved " + file)
	tabs.current_tab = StartPage.Tab.HISTORY
	await create_timer(1.0).timeout
	var history: HistoryScreen = start.get("_history")
	if args.size() > 4:
		var ride: int = args[4].to_int()
		var list: Control = history.get("_list")
		var entry: Button = list.get_child(ride)
		entry.button_pressed = true
		entry.pressed.emit()
		await create_timer(1.0).timeout
	root.get_texture().get_image().save_png(out.path_join("history-%s-top.png" % mode))
	var effort: RideEffort = history.get("_effort")
	var detail: Control = history.get("_detail")
	var details: ScrollContainer = detail.get_parent()
	details.scroll_vertical = int(effort.position.y)
	await create_timer(0.4).timeout
	root.get_texture().get_image().save_png(out.path_join("history-%s-effort.png" % mode))
	quit(0)
