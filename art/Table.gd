extends SceneTree
## Draws the launcher's table and what lies on it, from the game's own models where it has them.
## Every thing gets a picture of its own, so it can hop when the paper lands. See README.md.
const SIZE := Vector2i(2240,1260)
const HEIGHT := 2.0
var out := OS.get_cmdline_user_args()[0]
var view := SubViewport.new()
var stage := Node3D.new()
var things := {}
var rng := RandomNumberGenerator.new()

func plain(color: Color, rough := 0.9) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.roughness = rough
	return m

## Squares of a few close colors, as everything in the game is painted.
func squares(size: Vector2i, colors: Array, streak := 1) -> StandardMaterial3D:
	var image := Image.create(size.x,size.y,false,Image.FORMAT_RGB8)
	for y in size.y:
		var x := 0
		while x < size.x:
			var color: Color = colors[rng.randi_range(0,colors.size()-1)]
			for i in rng.randi_range(1,streak):
				if x < size.x: image.set_pixel(x,y,color)
				x += 1
	var m := plain(Color.WHITE)
	m.albedo_texture = ImageTexture.create_from_image(image)
	m.texture_filter = BaseMaterial3D.TEXTURE_FILTER_NEAREST
	return m

func add(parent: Node3D, mesh: Mesh, material: Material, at := Vector3.ZERO, turn := Vector3.ZERO, size := 1.0) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	parent.add_child(node)
	node.position = at
	node.rotation_degrees = turn
	node.scale = Vector3.ONE*size
	return node

func thing(name: String, at: Vector3, turn := 0.0) -> Node3D:
	var node := Node3D.new()
	stage.add_child(node)
	node.position = at
	node.rotation_degrees.y = turn
	things[name] = node
	return node

func box(size: Vector3) -> BoxMesh:
	var mesh := BoxMesh.new()
	mesh.size = size
	return mesh

func drum(radius: float, height: float, top := -1.0) -> CylinderMesh:
	var mesh := CylinderMesh.new()
	mesh.bottom_radius = radius
	mesh.top_radius = radius if top < 0.0 else top
	mesh.height = height
	mesh.radial_segments = 8
	mesh.rings = 1
	return mesh

func table() -> void:
	var z := -0.95
	while z < 0.9:
		var deep := rng.randf_range(0.27,0.34)
		var x := -1.7-rng.randf()*0.6
		while x < 1.7:
			var wide := rng.randf_range(1.3,2.1)
			var tone := rng.randf_range(0.82,1.1)
			var wood := ["4e2c1c","583220","643a25","53301e","47271a"].map(func(c): return Color(c)*tone)
			var mesh := BoxMesh.new()
			mesh.size = Vector3(wide-0.012,0.06,deep-0.014)
			# The box's own mapping gives the top a third by half of the picture.
			var paint := squares(Vector2i(roundi(wide/0.02),roundi(deep/0.02)),wood,7)
			paint.uv1_triplanar = false
			paint.uv1_scale = Vector3(3,2,1)
			add(stage,mesh,paint,Vector3(x+wide*0.5,-0.03+rng.randf_range(-0.004,0.004),z+deep*0.5))
			for side in [-1,1]: add(stage,box(Vector3(0.026,0.012,0.026)),plain(Color("2c2a30"),0.4),Vector3(x+wide*0.5+side*(wide*0.5-0.06),0.004,z+deep*0.5))
			x += wide
		z += deep
	add(stage,box(Vector3(5,0.02,4)),plain(Color("1b0d08")),Vector3(0,-0.09,0))

func cloth() -> void:
	var image := Image.create(48,48,false,Image.FORMAT_RGB8)
	for y in 48: for x in 48:
		var on := int(x/6.0)%2+int(y/6.0)%2
		var color: Color = [Color("ead7bd"),Color("cf5a58"),Color("a3242c")][on]
		image.set_pixel(x,y,color*rng.randf_range(0.92,1.05))
	var paint := plain(Color.WHITE)
	paint.albedo_texture = ImageTexture.create_from_image(image)
	paint.texture_filter = BaseMaterial3D.TEXTURE_FILTER_NEAREST
	add(stage,box(Vector3(1.1,0.012,1.1)),paint,Vector3(1.42,0.008,0.78),Vector3(0,38,0))
	paint.uv1_scale = Vector3(3,2,1)

func model(parent: Node3D, path: String, material: Material, height: float, turn := Vector3.ZERO) -> void:
	var mesh: Mesh = load(path)
	var bounds := mesh.get_aabb()
	var size := height/bounds.size.y
	var node := add(parent,mesh,material,Vector3.ZERO,turn,size)
	node.position = Vector3(0,-bounds.position.y*size,0)

func coin(parent: Node3D, at: Vector3, turn: float) -> void:
	var gold := plain(Color("c8841a"),0.5)
	gold.metallic = 0.0
	var light := plain(Color("e8ab35"),0.5)
	var dark := plain(Color("94570f"),0.5)
	add(parent,drum(0.075,0.018),gold,at,Vector3(0,turn,0))
	add(parent,drum(0.058,0.02),dark,at,Vector3(0,turn,0))
	add(parent,drum(0.052,0.022),light,at,Vector3(0,turn,0))
	add(parent,box(Vector3(0.036,0.026,0.036)),dark,at,Vector3(0,turn+45,0))
	add(parent,box(Vector3(0.022,0.03,0.022)),light,at,Vector3(0,turn+45,0))

func mug(parent: Node3D) -> void:
	var glaze := squares(Vector2i(16,12),[Color("2f8f93"),Color("3aa3a4"),Color("277c84"),Color("46b0ab")])
	var rim := plain(Color("65c9c0"))
	for i in 8:
		var angle := TAU*i/8.0
		var side := Vector3(cos(angle),0,sin(angle))
		add(parent,box(Vector3(0.024,0.25,0.098)),glaze,side*0.112+Vector3.UP*0.125,Vector3(0,-rad_to_deg(angle),0))
		add(parent,box(Vector3(0.034,0.02,0.102)),rim,side*0.112+Vector3.UP*0.255,Vector3(0,-rad_to_deg(angle),0))
	add(parent,drum(0.108,0.19),plain(Color("4a1d12"),0.25),Vector3(0,0.1,0),Vector3(0,22.5,0))
	add(parent,box(Vector3(0.03,0.004,0.018)),plain(Color("8a4530")),Vector3(0.03,0.198,-0.03))
	add(parent,box(Vector3(0.016,0.004,0.016)),plain(Color("8a4530")),Vector3(-0.02,0.198,0.03))
	for y in [0.07,0.19]: add(parent,box(Vector3(0.09,0.036,0.04)),glaze,Vector3(0.16,y,0))
	add(parent,box(Vector3(0.036,0.156,0.04)),glaze,Vector3(0.21,0.13,0))

func _initialize() -> void:
	rng.seed = 12
	await process_frame
	view.size = SIZE
	view.own_world_3d = true
	view.transparent_bg = true
	view.msaa_3d = Viewport.MSAA_8X
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(view)
	view.add_child(stage)
	var air := Environment.new()
	air.background_mode = Environment.BG_COLOR
	air.background_color = Color(0,0,0,0)
	air.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	air.ambient_light_color = Color("a89ac8")
	air.ambient_light_energy = 0.5
	air.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	var camera := Camera3D.new()
	camera.environment = air
	stage.add_child(camera)
	camera.position = Vector3(0,HEIGHT,0.0)
	camera.rotation_degrees.x = -90
	camera.fov = 37
	var sun := DirectionalLight3D.new()
	sun.light_color = Color("ffe0b8")
	sun.light_energy = 1.0
	sun.shadow_enabled = true
	sun.shadow_blur = 1.6
	stage.add_child(sun)
	sun.rotation_degrees = Vector3(-52,-62,0)

	table()
	cloth()
	var hub: Material = load("res://World/Hub/Palette.tres")
	model(thing("Lantern",Vector3(-1.02,0,-0.46),24),"res://World/Hub/Meshes/Lantern.obj",hub,0.5)
	mug(thing("Mug",Vector3(0.99,0,-0.36),38))
	var coins := thing("Coins",Vector3(-1.07,0,0.04))
	coin(coins,Vector3(0,0.012,0),20)
	coin(coins,Vector3(0.0,0.034,0.012),50)
	coin(coins,Vector3(0.05,0.012,0.17),5)
	var potion: Node3D = load("res://Items/Utility/SplashHealth.tscn").instantiate()
	thing("Potion",Vector3(-1.05,0.09,0.6),-30).add_child(potion)
	potion.scale = Vector3.ONE*0.8
	potion.rotation_degrees = Vector3(-62,20,0)
	var glow := OmniLight3D.new()
	glow.light_color = Color("ffa445")
	glow.light_energy = 1.5
	glow.omni_range = 1.9
	glow.position = Vector3(-0.92,0.42,-0.3)
	stage.add_child(glow)
	await shoot("Table",stage,false)
	for name in things: await shoot(name,things[name],true)
	quit()

func parts(node: Node) -> Array:
	return node.find_children("*","GeometryInstance3D",true,false)

func shoot(name: String, what: Node3D, alone: bool) -> void:
	var own := parts(what)
	for part in parts(stage):
		var is_thing := things.values().any(func(it): return it.is_ancestor_of(part))
		part.visible = not alone or part in own
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if is_thing and not alone else GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	for i in 6: await process_frame
	await RenderingServer.frame_post_draw
	view.get_texture().get_image().save_png(out.path_join(name+".png"))
