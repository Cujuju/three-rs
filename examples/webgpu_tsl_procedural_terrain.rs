//! Port of `three.js/examples/webgpu_tsl_procedural_terrain.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A 500 x 500 plane is displaced in the vertex stage by three octaves of
//! `mx_noise_float` over a warped position, evaluated three times per vertex:
//! once for the height and twice at a neighbour for the normal. The normal and
//! the displaced position reach the fragment stage in two `varying( vec3() )`
//! that `positionNode` assigns, so the shadow pass runs the same displacement.
//! A transmissive plane at y = -0.1 is the water.
//!
//! Dragging the ground moves the noise under it (`offset`), and
//! [`pointer_move`], [`pointer_down`] and [`pointer_up`] are the page's three
//! listeners. Nothing on this page draws from `Math.random`.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::nodes::materialx::mx_noise_float;
use three_rs::nodes::node::{FnDef, SettableValue};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    block, call, float, inline_fn, loop_options, mix, position_local, sign, step, to_var,
    to_varying, transform_normal_to_view, uniform_settable, vec3, vec3_join,
};
use three_rs::nodes::Type;
use three_rs::{
    plane_geometry, Background, Color, DirectionalLight, HdrLoader, Mesh, MeshBasicNodeMaterial,
    MeshPhysicalNodeMaterial, ObjectRef, PerspectiveCamera, Raycaster, Renderer,
    RendererParameters, Scene, ToneMapping, Vector2, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// `scene.environment`'s PMREM of the HDR.
    pub environment: PmremEnvironment,
    pub uniforms: Uniforms,
    pub drag: Drag,
}

/// The values of the page's `uniform()`s, which its GUI edits.
pub struct Uniforms {
    pub noise_iterations: SettableValue,
    pub position_frequency: SettableValue,
    pub warp_frequency: SettableValue,
    pub warp_strength: SettableValue,
    pub strength: SettableValue,
    pub offset: SettableValue,
    pub normal_look_up_shift: SettableValue,
    pub color_sand: SettableValue,
    pub color_grass: SettableValue,
    pub color_snow: SettableValue,
    pub color_rock: SettableValue,
}

/// The page's `drag`.
pub struct Drag {
    screen_coords: Vector2,
    prev_world_coords: Vector3,
    world_coords: Vector3,
    raycaster: Raycaster,
    down: bool,
    hover: bool,
    object: ObjectRef,
}

impl Drag {
    /// `drag.getIntersect()`.
    fn intersect(&mut self, camera: &PerspectiveCamera) -> Option<Vector3> {
        self.raycaster.set_from_camera(&self.screen_coords, camera);
        self.raycaster
            .intersect_object(&self.object, true)
            .first()
            .map(|hit| hit.point)
    }

    /// `drag.update()`, less the cursor it sets.
    fn update(&mut self, camera: &PerspectiveCamera, offset: &SettableValue) {
        let intersect = self.intersect(camera);
        self.hover = intersect.is_some();

        if let (Some(point), true) = (intersect, self.down) {
            self.world_coords = point;
            let mut value = offset.get();
            value[0] += self.prev_world_coords.x - self.world_coords.x;
            value[1] += self.prev_world_coords.z - self.world_coords.z;
            offset.set(value);
        }

        self.prev_world_coords = self.world_coords;
    }
}

/// The terrain's `MeshStandardNodeMaterial`, from `const material = …` down to
/// `material.colorNode`.
pub fn terrain_material() -> (MeshBasicNodeMaterial, Uniforms) {
    //   const material = new THREE.MeshStandardNodeMaterial( {
    //       metalness: 0,
    //       roughness: 0.5,
    //       color: '#85d534'
    //   } );
    let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0x85d534), 0.5, 0.0);

    let uniform_f32 = |v: f64| uniform_settable(Type::F32, vec![v]);
    let uniform_color = |hex: u32| {
        let c = Color::from_hex(hex);
        uniform_settable(Type::Vec3, vec![c.r, c.g, c.b])
    };
    let (noise_iterations, noise_iterations_value) = uniform_f32(3.0);
    let (position_frequency, position_frequency_value) = uniform_f32(0.175);
    let (warp_frequency, warp_frequency_value) = uniform_f32(6.0);
    let (warp_strength, warp_strength_value) = uniform_f32(1.0);
    let (strength, strength_value) = uniform_f32(10.0);
    let (offset, offset_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let (normal_look_up_shift, normal_look_up_shift_value) = uniform_f32(0.01);
    let (color_sand, color_sand_value) = uniform_color(0xffe894);
    let (color_grass, color_grass_value) = uniform_color(0x85d534);
    let (color_snow, color_snow_value) = uniform_color(0xffffff);
    let (color_rock, color_rock_value) = uniform_color(0xbfbd8d);

    //   const vNormal = varying( vec3() );
    //   const vPosition = varying( vec3() );
    let v_normal = to_varying(None, vec3(0.0, 0.0, 0.0));
    let v_position = to_varying(None, vec3(0.0, 0.0, 0.0));

    //   const terrainElevation = Fn( ( [ position ] ) => { … } );
    let terrain_elevation: Rc<FnDef> = {
        let offset = offset.clone();
        inline_fn(1, Type::F32, move |a| {
            //   const warpedPosition = position.add( offset ).toVar();
            //   warpedPosition.addAssign( mx_noise_float( warpedPosition.mul( positionFrequency )
            //       .mul( warpFrequency ), 1, 0 ).mul( warpStrength ) );
            let warped_position = to_var(None, a[0].add(&offset));
            let warp = warped_position.add_assign(
                mx_noise_float(
                    warped_position
                        .mul(&position_frequency)
                        .mul(&warp_frequency),
                    1.0,
                    0.0,
                )
                .mul(&warp_strength),
            );

            //   const elevation = float( 0 ).toVar();
            //   Loop( { type: 'float', start: float( 1 ), end: noiseIterations.toFloat(),
            //       condition: '<=' }, ( { i } ) => { … } );
            let elevation = to_var(None, float(0.0));
            let octaves = loop_options(
                "i",
                Type::F32,
                float(1.0),
                noise_iterations.clone(),
                "<=",
                |i| {
                    let noise_input = warped_position
                        .mul(&position_frequency)
                        .mul(i.mul(2.0))
                        .add(i.mul(987.0));
                    let noise = mx_noise_float(noise_input, 1.0, 0.0).div(i.add(1.0).mul(2.0));
                    vec![elevation.add_assign(noise)]
                },
            );

            //   const elevationSign = sign( elevation );
            //   elevation.assign( elevation.abs().pow( 2 ).mul( elevationSign ).mul( strength ) );
            let elevation_sign = sign(&elevation);
            let shaped =
                elevation.assign(elevation.abs().pow(2.0).mul(elevation_sign).mul(&strength));

            block(
                vec![
                    warped_position.clone(),
                    warp,
                    elevation.clone(),
                    octaves,
                    shaped,
                ],
                elevation,
            )
        })
    };

    //   material.positionNode = Fn( () => { … } )();
    material.position_node = Some({
        // neighbours positions
        let neighbour_a = to_var(
            None,
            position_local().add(vec3_join(vec![
                normal_look_up_shift.clone(),
                float(0.0),
                float(0.0),
            ])),
        );
        let neighbour_b = to_var(
            None,
            position_local().add(vec3_join(vec![
                float(0.0),
                float(0.0),
                normal_look_up_shift.negate(),
            ])),
        );

        // elevations
        let position = to_var(None, position_local());
        let elevation = call(&terrain_elevation, vec![position_local().xz()]);
        let lift = position.y().add_assign(elevation);
        let lift_a = neighbour_a
            .y()
            .add_assign(call(&terrain_elevation, vec![neighbour_a.xz()]));
        let lift_b = neighbour_b
            .y()
            .add_assign(call(&terrain_elevation, vec![neighbour_b.xz()]));

        // compute normal
        let to_a = neighbour_a.sub(&position).normalize();
        let to_b = neighbour_b.sub(&position).normalize();

        block(
            vec![
                neighbour_a,
                neighbour_b,
                position.clone(),
                lift,
                lift_a,
                lift_b,
                v_normal.assign(to_a.cross(to_b)),
                // varyings
                v_position.assign(position.add(vec3_join(vec![
                    offset.x(),
                    float(0.0),
                    offset.y(),
                ]))),
            ],
            position,
        )
    });

    //   material.normalNode = transformNormalToView( vNormal );
    material.normal_node = Some(transform_normal_to_view(&v_normal));

    //   material.colorNode = Fn( () => { … } )();
    material.color_node = Some({
        let final_color = to_var(None, color_sand);

        // grass
        let grass_mix = step(-0.06, v_position.y());
        let grass = final_color.assign(mix(&final_color, color_grass, grass_mix));

        // rock
        let rock_mix = step(0.5, v_normal.dot(vec3(0.0, 1.0, 0.0)))
            .one_minus()
            .mul(step(-0.06, v_position.y()));
        let rock = final_color.assign(mix(&final_color, color_rock, rock_mix));

        // snow
        let snow_threshold = mx_noise_float(v_position.xz().mul(25.0), 1.0, 0.0)
            .mul(0.1)
            .add(0.45);
        let snow_mix = step(snow_threshold, v_position.y());
        let snow = final_color.assign(mix(&final_color, color_snow, snow_mix));

        block(vec![final_color.clone(), grass, rock, snow], final_color)
    });

    (
        material,
        Uniforms {
            noise_iterations: noise_iterations_value,
            position_frequency: position_frequency_value,
            warp_frequency: warp_frequency_value,
            warp_strength: warp_strength_value,
            strength: strength_value,
            offset: offset_value,
            normal_look_up_shift: normal_look_up_shift_value,
            color_sand: color_sand_value,
            color_grass: color_grass_value,
            color_snow: color_snow_value,
            color_rock: color_rock_value,
        },
    )
}

pub fn init() -> App {
    //   camera = new THREE.PerspectiveCamera( 35, window.innerWidth / window.innerHeight, 0.1, 100 );
    //   camera.position.set( - 10, 8, - 2.2 );
    let mut camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(-10.0, 8.0, -2.2);

    // The page makes its renderer last; the PMREM below needs one.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.shadow_map_enabled = true;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut scene = Scene::new();

    // environment

    //   scene.background = environmentMap;
    //   scene.backgroundBlurriness = 0.5;
    //   scene.environment = environmentMap;
    let environment_map = HdrLoader::new()
        .load(
            three_rs::testing::three_js_dir()
                .join("examples/textures/equirectangular/pedestrian_overpass_1k.hdr"),
        )
        .expect("pedestrian_overpass_1k.hdr");
    let mut environment = PmremEnvironment::from_equirectangular(&environment_map);
    environment.update(&mut renderer).unwrap();
    scene.background = Some(Background::Equirectangular(environment_map));
    scene.background_blurriness = 0.5;
    scene.environment = Some(environment.handle());

    // lights

    let directional_light = DirectionalLight::new(Color::from_hex(0xffffff), 2.0);
    {
        let mut object = directional_light.borrow_mut();
        object.position.set(6.25, 3.0, 4.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.set(1024.0, 1024.0);
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(30.0);
        shadow.camera.set_bounds(-8.0, 8.0, 8.0, -8.0);
        shadow.normal_bias = 0.05;
    }
    scene.add(&directional_light);

    // terrain

    let (material, uniforms) = terrain_material();

    //   const geometry = new THREE.PlaneGeometry( 10, 10, 500, 500 );
    //   geometry.deleteAttribute( 'uv' );
    //   geometry.deleteAttribute( 'normal' );
    //   geometry.rotateX( - Math.PI * 0.5 );
    let mut geometry = plane_geometry(10.0, 10.0, 500, 500);
    geometry.delete_attribute("uv");
    geometry.delete_attribute("normal");
    geometry.rotate_x(-PI * 0.5);

    let terrain = Mesh::new(Rc::new(geometry), material);
    terrain.borrow_mut().receive_shadow = true;
    terrain.borrow_mut().cast_shadow = true;
    scene.add(&terrain);

    // water

    //   new THREE.MeshPhysicalMaterial( {
    //       transmission: 1,
    //       roughness: 0.5,
    //       ior: 1.333,
    //       color: '#4db2ff'
    //   } )
    let mut water_material =
        MeshPhysicalNodeMaterial::physical(Color::from_hex(0x4db2ff), 0.5, 0.0);
    water_material.transmission = 1.0;
    water_material.ior = 1.333;
    let water = Mesh::new(Rc::new(plane_geometry(10.0, 10.0, 1, 1)), water_material);
    water.borrow_mut().set_rotation(-PI * 0.5, 0.0, 0.0);
    water.borrow_mut().position.y = -0.1;
    scene.add(&water);

    // drag

    let object = Mesh::new(
        Rc::new(plane_geometry(10.0, 10.0, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    object.borrow_mut().set_rotation(-PI * 0.5, 0.0, 0.0);
    object.borrow_mut().visible = false;
    scene.add(&object);
    let drag = Drag {
        screen_coords: Vector2::default(),
        prev_world_coords: Vector3::ZERO,
        world_coords: Vector3::ZERO,
        raycaster: Raycaster::default(),
        down: false,
        hover: false,
        object,
    };

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_polar_angle = PI * 0.45;
    controls.target.y = -0.5;
    controls.enable_damping = true;
    controls.min_distance = 0.1;
    controls.max_distance = 50.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        environment,
        uniforms,
        drag,
    }
}

/// The page's `animate()`: `controls.update()`, `drag.update()`, then
/// `renderer.render()`.
pub fn animate(app: &mut App) {
    let _ = app.controls.update(&mut app.camera, None);

    app.drag.update(&app.camera, &app.uniforms.offset);

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `pointermove` listener: `x` and `y` are `clientX` / `clientY` in
/// a window of `width` x `height`.
pub fn pointer_move(app: &mut App, x: f64, y: f64, width: f64, height: f64) {
    app.drag.screen_coords.x = (x / width - 0.5) * 2.0;
    app.drag.screen_coords.y = -(y / height - 0.5) * 2.0;
}

/// The page's `pointerdown` listener.
pub fn pointer_down(app: &mut App) {
    if app.drag.hover {
        app.controls.enabled = false;
        app.drag.down = true;
        app.drag.object.borrow_mut().scale.set_scalar(10.0);

        if let Some(point) = app.drag.intersect(&app.camera) {
            app.drag.prev_world_coords = point;
            app.drag.world_coords = point;
        }
    }
}

/// The page's `pointerup` listener.
pub fn pointer_up(app: &mut App) {
    app.drag.down = false;
    app.controls.enabled = true;
    app.drag.object.borrow_mut().scale.set_scalar(1.0);
}

/// The page's `onWindowResize()`. The rung harness never calls this.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_tsl_procedural_terrain.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
