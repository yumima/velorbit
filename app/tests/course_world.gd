class_name CourseWorld
extends RefCounted
## The opened course's 3D world for tests and pictures that start a ride without the Ride button,
## which builds it (R370).


## Whether it is there within `seconds`.
static func build(orqwa: OrqwaApp, seconds: float) -> bool:
	var tree: SceneTree = Engine.get_main_loop()
	var until: int = Time.get_ticks_msec() + roundi(seconds * 1000.0)
	while not orqwa.can_draw_world() and Time.get_ticks_msec() < until:
		# Refused while the course itself is still being opened.
		orqwa.build_world(false, INF)
		await tree.create_timer(0.5).timeout
	return orqwa.can_draw_world()
