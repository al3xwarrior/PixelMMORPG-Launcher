extends SceneTree
## Takes the paper's first front-page photo in the game's own menu scene, where a skeleton has
## been looking for its head all along. Also draws the head and the rest of it by themselves,
## for the progress bar. See README.md.
var out := OS.get_cmdline_user_args()[0]

func snap(name: String) -> void:
	for i in 4: await process_frame
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(out.path_join(name+".png"))

func _initialize() -> void:
	root.size = Vector2i(1280,900)
	var Menu := load("res://Menu/MainMenu.gd")
	Menu.seen = true
	var menu: Node = load("res://Menu/MainMenu.tscn").instantiate()
	root.add_child(menu)
	current_scene = menu
	while menu.opening == null or not menu.opening.done: await process_frame
	await create_timer(1.5).timeout
	for layer in root.find_children("*","CanvasLayer",true,false): layer.visible = false
	var opening = menu.opening
	var crypt = opening.crypt
	menu.set_process(false)
	opening.set_process(false)
	opening.chatter.set_process(false)
	if crypt.seeker.steps: crypt.seeker.steps.kill()
	crypt.hero.hide()
	crypt.trapdoor.hide()
	var body = crypt.owner_of_it
	body.set_process(true)
	body.accept(Vector3(-0.55,0,-108.75),0.35,0,0,1.0,0,0.0,1)
	body.global_position = Vector3(-0.55,0,-108.75)
	body.rotation.y = 0.35
	var skull = opening.skull
	skull.set_process(false)
	skull.global_position = Vector3(0.95,0.0,-108.35)
	skull.rotation = Vector3(0,-0.45,0.16)
	for light in [[Color("ffb765"),3.2,Vector3(-2.2,2.3,-108.6)],[Color("ffe2bd"),1.2,Vector3(1.6,1.6,-107.4)]]:
		var lamp := OmniLight3D.new()
		lamp.light_color = light[0]
		lamp.light_energy = light[1]
		lamp.omni_range = 7.0
		crypt.add_child(lamp)
		lamp.global_position = light[2]
	var camera = opening.camera
	camera.fov = 40
	camera.look_at_from_position(Vector3(0.35,0.95,-105.1),Vector3(0.1,0.74,-108.9))
	for i in 3:
		await create_timer(0.7).timeout
		await snap("Photo%d" % i)
	# Now without the world around them.
	for one in crypt.get_children(): if one is Node3D and one not in [body,skull,crypt.boss] and not one is Light3D: one.hide()
	crypt.boss.global_position.y = -50.0
	crypt.boss.set_process(false)
	root.transparent_bg = true
	var clear: Environment = camera.environment.duplicate()
	clear.background_mode = Environment.BG_COLOR
	clear.background_color = Color(0,0,0,0)
	clear.fog_enabled = false
	clear.volumetric_fog_enabled = false
	clear.glow_enabled = false
	clear.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	clear.ambient_light_color = Color.WHITE
	clear.ambient_light_energy = 0.9
	camera.environment = clear
	skull.hide()
	body.rotation.y = -PI*0.42
	body.accept(body.global_position,-PI*0.42,0,0,1.0,0,0.0,1)
	camera.look_at_from_position(body.global_position+Vector3(0,0.7,3.0),body.global_position+Vector3(0,0.7,0))
	await create_timer(0.6).timeout
	await snap("Body")
	body.hide()
	skull.show()
	skull.rotation = Vector3(0,PI*0.25,0)
	camera.look_at_from_position(skull.global_position+Vector3(0,0.3,1.4),skull.global_position+Vector3(0,0.25,0))
	await snap("Skull")
	quit()
