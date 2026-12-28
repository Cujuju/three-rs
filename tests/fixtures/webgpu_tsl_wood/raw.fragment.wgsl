// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms
@binding( 1 ) @group( 1 ) var nodeUniform32_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform32 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform33_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform33 : texture_cube<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : vec3<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : mat4x4<f32>,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform23 : f32,
	nodeUniform24 : mat3x3<f32>,
	nodeUniform25 : f32,
	nodeUniform26 : vec3<f32>,
	nodeUniform27 : f32,
	nodeUniform28 : f32,
	nodeUniform29 : f32,
	nodeUniform30 : vec3<f32>,
	nodeUniform31 : f32,
	nodeUniform34 : mat4x4<f32>,
	nodeUniform36 : f32,
	nodeUniform37 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> IOR : f32;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> Clearcoat : f32;
var<private> ClearcoatRoughness : f32;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> clearcoatRadiance : vec3<f32>;
var<private> clearcoatSpecularDirect : vec3<f32>;
var<private> clearcoatSpecularIndirect : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> clearcoatNormalView : vec3<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn58 ( x : f32 ) -> i32 {

	var nodeVar0 : f32;

	nodeVar0 = x;

	return i32( floor( nodeVar0 ) );

}


fn fn75 ( t : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = t;

	return ( ( ( nodeVar0 * nodeVar0 ) * nodeVar0 ) * ( ( nodeVar0 * ( ( nodeVar0 * 6.0 ) - 15.0 ) ) + 10.0 ) );

}


fn fn71 ( x : u32, k : i32 ) -> u32 {

	var nodeVar0 : i32;
	var nodeVar1 : u32;

	nodeVar0 = k;
	nodeVar1 = x;

	return ( ( nodeVar1 << u32( nodeVar0 ) ) | ( nodeVar1 >> u32( ( 32 - nodeVar0 ) ) ) );

}


fn fn73 ( a : u32, b : u32, c : u32 ) -> u32 {

	var nodeVar0 : u32;
	var nodeVar1 : u32;
	var nodeVar2 : u32;

	nodeVar0 = c;
	nodeVar1 = b;
	nodeVar2 = a;
	nodeVar0 = ( nodeVar0 ^ nodeVar1 );
	nodeVar0 = ( nodeVar0 - fn71( nodeVar1, 14 ) );
	nodeVar2 = ( nodeVar2 ^ nodeVar0 );
	nodeVar2 = ( nodeVar2 - fn71( nodeVar0, 11 ) );
	nodeVar1 = ( nodeVar1 ^ nodeVar2 );
	nodeVar1 = ( nodeVar1 - fn71( nodeVar2, 25 ) );
	nodeVar0 = ( nodeVar0 ^ nodeVar1 );
	nodeVar0 = ( nodeVar0 - fn71( nodeVar1, 16 ) );
	nodeVar2 = ( nodeVar2 ^ nodeVar0 );
	nodeVar2 = ( nodeVar2 - fn71( nodeVar0, 4 ) );
	nodeVar1 = ( nodeVar1 ^ nodeVar2 );
	nodeVar1 = ( nodeVar1 - fn71( nodeVar2, 14 ) );
	nodeVar0 = ( nodeVar0 ^ nodeVar1 );
	nodeVar0 = ( nodeVar0 - fn71( nodeVar1, 24 ) );

	return nodeVar0;

}


fn fn78 ( x : i32, y : i32, z : i32 ) -> u32 {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : u32;
	var nodeVar4 : u32;
	var nodeVar5 : u32;
	var nodeVar6 : u32;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = 3u;
	nodeVar4 = 0u;
	nodeVar5 = 0u;
	nodeVar6 = 0u;
	nodeVar6 = ( ( 3735928559u + ( nodeVar3 << 2u ) ) + 13u );
	nodeVar5 = nodeVar6;
	nodeVar4 = nodeVar5;
	nodeVar4 = ( nodeVar4 + u32( nodeVar2 ) );
	nodeVar5 = ( nodeVar5 + u32( nodeVar1 ) );
	nodeVar6 = ( nodeVar6 + u32( nodeVar0 ) );

	return fn73( nodeVar4, nodeVar5, nodeVar6 );

}


fn fn82 ( x : i32, y : i32, z : i32 ) -> vec3<u32> {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : u32;
	var nodeVar4 : vec3<u32>;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = fn78( nodeVar2, nodeVar1, nodeVar0 );
	nodeVar4 = vec3<u32>( 0u, 0u, 0u );
	nodeVar4.x = ( nodeVar3 & 255u );
	nodeVar4.y = ( ( nodeVar3 >> 8u ) & 255u );
	nodeVar4.z = ( ( nodeVar3 >> 16u ) & 255u );

	return nodeVar4;

}


fn fn56 ( b : bool, t : f32, f : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : bool;
	var nodeVar3 : f32;

	nodeVar0 = f;
	nodeVar1 = t;
	nodeVar2 = b;

	return select( nodeVar0, nodeVar1, nodeVar2 );

}


fn fn57 ( val : f32, b : bool ) -> f32 {

	var nodeVar0 : bool;
	var nodeVar1 : f32;
	var nodeVar2 : f32;

	nodeVar0 = b;
	nodeVar1 = val;

	return select( nodeVar1, ( - nodeVar1 ), nodeVar0 );

}


fn fn64 ( hash : u32, x : f32, y : f32, z : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : u32;
	var nodeVar4 : u32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = hash;
	nodeVar4 = ( nodeVar3 & 15u );
	nodeVar5 = fn56( ( nodeVar4 < 8u ), nodeVar2, nodeVar1 );
	nodeVar6 = fn56( ( nodeVar4 < 4u ), nodeVar1, fn56( ( ( nodeVar4 == 12u ) || ( nodeVar4 == 14u ) ), nodeVar2, nodeVar0 ) );

	return ( fn57( nodeVar5, bool( ( nodeVar4 & 1u ) ) ) + fn57( nodeVar6, bool( ( nodeVar4 & 2u ) ) ) );

}


fn fn66 ( hash : vec3<u32>, x : f32, y : f32, z : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : vec3<u32>;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = hash;

	return vec3<f32>( fn64( nodeVar3.x, nodeVar2, nodeVar1, nodeVar0 ), fn64( nodeVar3.y, nodeVar2, nodeVar1, nodeVar0 ), fn64( nodeVar3.z, nodeVar2, nodeVar1, nodeVar0 ) );

}


fn fn62 ( v0 : vec3<f32>, v1 : vec3<f32>, v2 : vec3<f32>, v3 : vec3<f32>, v4 : vec3<f32>, v5 : vec3<f32>, v6 : vec3<f32>, v7 : vec3<f32>, s : f32, t : f32, r : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : vec3<f32>;
	var nodeVar5 : vec3<f32>;
	var nodeVar6 : vec3<f32>;
	var nodeVar7 : vec3<f32>;
	var nodeVar8 : vec3<f32>;
	var nodeVar9 : vec3<f32>;
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : f32;
	var nodeVar12 : f32;
	var nodeVar13 : f32;

	nodeVar0 = r;
	nodeVar1 = t;
	nodeVar2 = s;
	nodeVar3 = v7;
	nodeVar4 = v6;
	nodeVar5 = v5;
	nodeVar6 = v4;
	nodeVar7 = v3;
	nodeVar8 = v2;
	nodeVar9 = v1;
	nodeVar10 = v0;
	nodeVar11 = ( 1.0 - nodeVar2 );
	nodeVar12 = ( 1.0 - nodeVar1 );
	nodeVar13 = ( 1.0 - nodeVar0 );

	return ( ( vec3<f32>( nodeVar13 ) * ( ( vec3<f32>( nodeVar12 ) * ( ( nodeVar10 * vec3<f32>( nodeVar11 ) ) + ( nodeVar9 * vec3<f32>( nodeVar2 ) ) ) ) + ( vec3<f32>( nodeVar1 ) * ( ( nodeVar8 * vec3<f32>( nodeVar11 ) ) + ( nodeVar7 * vec3<f32>( nodeVar2 ) ) ) ) ) ) + ( vec3<f32>( nodeVar0 ) * ( ( vec3<f32>( nodeVar12 ) * ( ( nodeVar6 * vec3<f32>( nodeVar11 ) ) + ( nodeVar5 * vec3<f32>( nodeVar2 ) ) ) ) + ( vec3<f32>( nodeVar1 ) * ( ( nodeVar4 * vec3<f32>( nodeVar11 ) ) + ( nodeVar3 * vec3<f32>( nodeVar2 ) ) ) ) ) ) );

}


fn fn70 ( v : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = v;

	return ( vec3<f32>( 0.982 ) * nodeVar0 );

}


fn fn86 ( p : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;
	var nodeVar13 : vec3<f32>;

	nodeVar0 = p;
	nodeVar1 = 0;
	nodeVar2 = 0;
	nodeVar3 = 0;
	nodeVar4 = nodeVar0.x;
	nodeVar1 = fn58( nodeVar4 );
	nodeVar5 = ( nodeVar4 - f32( nodeVar1 ) );
	nodeVar6 = nodeVar0.y;
	nodeVar2 = fn58( nodeVar6 );
	nodeVar7 = ( nodeVar6 - f32( nodeVar2 ) );
	nodeVar8 = nodeVar0.z;
	nodeVar3 = fn58( nodeVar8 );
	nodeVar9 = ( nodeVar8 - f32( nodeVar3 ) );
	nodeVar10 = fn75( nodeVar5 );
	nodeVar11 = fn75( nodeVar7 );
	nodeVar12 = fn75( nodeVar9 );
	nodeVar13 = fn62( fn66( fn82( nodeVar1, nodeVar2, nodeVar3 ), nodeVar5, nodeVar7, nodeVar9 ), fn66( fn82( ( nodeVar1 + 1 ), nodeVar2, nodeVar3 ), ( nodeVar5 - 1.0 ), nodeVar7, nodeVar9 ), fn66( fn82( nodeVar1, ( nodeVar2 + 1 ), nodeVar3 ), nodeVar5, ( nodeVar7 - 1.0 ), nodeVar9 ), fn66( fn82( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), nodeVar3 ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), nodeVar9 ), fn66( fn82( nodeVar1, nodeVar2, ( nodeVar3 + 1 ) ), nodeVar5, nodeVar7, ( nodeVar9 - 1.0 ) ), fn66( fn82( ( nodeVar1 + 1 ), nodeVar2, ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), nodeVar7, ( nodeVar9 - 1.0 ) ), fn66( fn82( nodeVar1, ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), nodeVar5, ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), fn66( fn82( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), nodeVar10, nodeVar11, nodeVar12 );

	return fn70( nodeVar13 );

}


fn fn77 ( x : i32, y : i32 ) -> u32 {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : u32;
	var nodeVar3 : u32;
	var nodeVar4 : u32;
	var nodeVar5 : u32;

	nodeVar0 = y;
	nodeVar1 = x;
	nodeVar2 = 2u;
	nodeVar3 = 0u;
	nodeVar4 = 0u;
	nodeVar5 = 0u;
	nodeVar5 = ( ( 3735928559u + ( nodeVar2 << 2u ) ) + 13u );
	nodeVar4 = nodeVar5;
	nodeVar3 = nodeVar4;
	nodeVar3 = ( nodeVar3 + u32( nodeVar1 ) );
	nodeVar4 = ( nodeVar4 + u32( nodeVar0 ) );

	return fn73( nodeVar3, nodeVar4, nodeVar5 );

}


fn fn63 ( hash : u32, x : f32, y : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : u32;
	var nodeVar3 : u32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;

	nodeVar0 = y;
	nodeVar1 = x;
	nodeVar2 = hash;
	nodeVar3 = ( nodeVar2 & 7u );
	nodeVar4 = fn56( ( nodeVar3 < 4u ), nodeVar1, nodeVar0 );
	nodeVar5 = ( 2.0 * fn56( ( nodeVar3 < 4u ), nodeVar0, nodeVar1 ) );

	return ( fn57( nodeVar4, bool( ( nodeVar3 & 1u ) ) ) + fn57( nodeVar5, bool( ( nodeVar3 & 2u ) ) ) );

}


fn fn59 ( v0 : f32, v1 : f32, v2 : f32, v3 : f32, s : f32, t : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;

	nodeVar0 = t;
	nodeVar1 = s;
	nodeVar2 = v3;
	nodeVar3 = v2;
	nodeVar4 = v1;
	nodeVar5 = v0;
	nodeVar6 = ( 1.0 - nodeVar1 );

	return ( ( ( 1.0 - nodeVar0 ) * ( ( nodeVar5 * nodeVar6 ) + ( nodeVar4 * nodeVar1 ) ) ) + ( nodeVar0 * ( ( nodeVar3 * nodeVar6 ) + ( nodeVar2 * nodeVar1 ) ) ) );

}


fn fn67 ( v : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = v;

	return ( 0.6616 * nodeVar0 );

}


fn fn83 ( p : vec2<f32> ) -> f32 {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;

	nodeVar0 = p;
	nodeVar1 = 0;
	nodeVar2 = 0;
	nodeVar3 = nodeVar0.x;
	nodeVar1 = fn58( nodeVar3 );
	nodeVar4 = ( nodeVar3 - f32( nodeVar1 ) );
	nodeVar5 = nodeVar0.y;
	nodeVar2 = fn58( nodeVar5 );
	nodeVar6 = ( nodeVar5 - f32( nodeVar2 ) );
	nodeVar7 = fn75( nodeVar4 );
	nodeVar8 = fn75( nodeVar6 );
	nodeVar9 = fn59( fn63( fn77( nodeVar1, nodeVar2 ), nodeVar4, nodeVar6 ), fn63( fn77( ( nodeVar1 + 1 ), nodeVar2 ), ( nodeVar4 - 1.0 ), nodeVar6 ), fn63( fn77( nodeVar1, ( nodeVar2 + 1 ) ), nodeVar4, ( nodeVar6 - 1.0 ) ), fn63( fn77( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ) ), ( nodeVar4 - 1.0 ), ( nodeVar6 - 1.0 ) ), nodeVar7, nodeVar8 );

	return fn67( nodeVar9 );

}


fn voronoi3d ( x: vec3<f32>, smoothness: f32, randomness: f32 ) -> f32
    {
        let p = floor(x);
        let f = fract(x);

        var res = 0.0;
        var totalWeight = 0.0;
        
        for (var k = -1; k <= 1; k++)
        {
            for (var j = -1; j <= 1; j++)
            {
                for (var i = -1; i <= 1; i++)
                {
                    let b = vec3<f32>(f32(i), f32(j), f32(k));
                    let hashOffset = hash3d(p + b) * randomness;
                    let r = b - f + hashOffset;
                    let d = length(r);
                    
                    let weight = exp(-d * d / max(smoothness * smoothness, 0.001));
                    res += d * weight;
                    totalWeight += weight;
                }
            }
        }
        
        if (totalWeight > 0.0)
        {
            res /= totalWeight;
        }
        
        return smoothstep(0.0, 1.0, res);
    }

    fn hash3d(p: vec3<f32>) -> vec3<f32>
    {
        var p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
        p3 += dot(p3, p3.yzx + 33.33);
        return fract((p3.xxy + p3.yzz) * p3.zyx);
    }


fn fn61 ( v0 : f32, v1 : f32, v2 : f32, v3 : f32, v4 : f32, v5 : f32, v6 : f32, v7 : f32, s : f32, t : f32, r : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;
	var nodeVar13 : f32;

	nodeVar0 = r;
	nodeVar1 = t;
	nodeVar2 = s;
	nodeVar3 = v7;
	nodeVar4 = v6;
	nodeVar5 = v5;
	nodeVar6 = v4;
	nodeVar7 = v3;
	nodeVar8 = v2;
	nodeVar9 = v1;
	nodeVar10 = v0;
	nodeVar11 = ( 1.0 - nodeVar2 );
	nodeVar12 = ( 1.0 - nodeVar1 );
	nodeVar13 = ( 1.0 - nodeVar0 );

	return ( ( nodeVar13 * ( ( nodeVar12 * ( ( nodeVar10 * nodeVar11 ) + ( nodeVar9 * nodeVar2 ) ) ) + ( nodeVar1 * ( ( nodeVar8 * nodeVar11 ) + ( nodeVar7 * nodeVar2 ) ) ) ) ) + ( nodeVar0 * ( ( nodeVar12 * ( ( nodeVar6 * nodeVar11 ) + ( nodeVar5 * nodeVar2 ) ) ) + ( nodeVar1 * ( ( nodeVar4 * nodeVar11 ) + ( nodeVar3 * nodeVar2 ) ) ) ) ) );

}


fn fn68 ( v : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = v;

	return ( 0.982 * nodeVar0 );

}


fn fn84 ( p : vec3<f32> ) -> f32 {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;
	var nodeVar13 : f32;

	nodeVar0 = p;
	nodeVar1 = 0;
	nodeVar2 = 0;
	nodeVar3 = 0;
	nodeVar4 = nodeVar0.x;
	nodeVar1 = fn58( nodeVar4 );
	nodeVar5 = ( nodeVar4 - f32( nodeVar1 ) );
	nodeVar6 = nodeVar0.y;
	nodeVar2 = fn58( nodeVar6 );
	nodeVar7 = ( nodeVar6 - f32( nodeVar2 ) );
	nodeVar8 = nodeVar0.z;
	nodeVar3 = fn58( nodeVar8 );
	nodeVar9 = ( nodeVar8 - f32( nodeVar3 ) );
	nodeVar10 = fn75( nodeVar5 );
	nodeVar11 = fn75( nodeVar7 );
	nodeVar12 = fn75( nodeVar9 );
	nodeVar13 = fn61( fn64( fn78( nodeVar1, nodeVar2, nodeVar3 ), nodeVar5, nodeVar7, nodeVar9 ), fn64( fn78( ( nodeVar1 + 1 ), nodeVar2, nodeVar3 ), ( nodeVar5 - 1.0 ), nodeVar7, nodeVar9 ), fn64( fn78( nodeVar1, ( nodeVar2 + 1 ), nodeVar3 ), nodeVar5, ( nodeVar7 - 1.0 ), nodeVar9 ), fn64( fn78( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), nodeVar3 ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), nodeVar9 ), fn64( fn78( nodeVar1, nodeVar2, ( nodeVar3 + 1 ) ), nodeVar5, nodeVar7, ( nodeVar9 - 1.0 ) ), fn64( fn78( ( nodeVar1 + 1 ), nodeVar2, ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), nodeVar7, ( nodeVar9 - 1.0 ) ), fn64( fn78( nodeVar1, ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), nodeVar5, ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), fn64( fn78( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), nodeVar10, nodeVar11, nodeVar12 );

	return fn68( nodeVar13 );

}


fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) positionLocal : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = max( ( length( v_positionView ) / 10.0 ), 1.0 );

	if ( true ) {


		if ( true ) {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar1 = max( min( nodeConst1, object.nodeUniform10 ), 0.0 );

		} else {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar1 = nodeConst1;

		}

		let nodeConst2 = ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst3 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform7, object.nodeUniform7, object.nodeUniform8 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( nodeVar1 ) ) * normalize( nodeConst2 ) ) + nodeConst2 );
		let nodeConst4 = ( nodeConst3 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst5 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform6, object.nodeUniform6, 0.17 ) * nodeConst3 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform11 ) ) * normalize( nodeConst4 ) ) + nodeConst4 );
		let nodeConst6 = ( nodeConst5 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst7 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform5, object.nodeUniform5, 0.17 ) * nodeConst5 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform12 ) ) * normalize( nodeConst6 ) ) + nodeConst6 );
		let nodeConst8 = length( nodeConst7 );
		let nodeConst9 = ( fract( ( ( ( ( ( ( ( fn83( vec2<f32>( ( nodeConst8 * object.nodeUniform13 ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * object.nodeUniform14 ) + nodeConst8 ) * ( 1.0 / object.nodeUniform15 ) ) ) * object.nodeUniform16 );
		let nodeConst10 = ( 0.0 + ( ( ( nodeConst9 - 0.0 ) / ( object.nodeUniform17 - 0.0 ) ) * ( 1.0 - 0.0 ) ) );
		nodeVar0 = max( min( nodeConst10, 1.0 ), 0.0 );

	} else {


		if ( true ) {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar2 = max( min( nodeConst1, object.nodeUniform10 ), 0.0 );

		} else {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar2 = nodeConst1;

		}

		let nodeConst2 = ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst3 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform7, object.nodeUniform7, object.nodeUniform8 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( nodeVar2 ) ) * normalize( nodeConst2 ) ) + nodeConst2 );
		let nodeConst4 = ( nodeConst3 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst5 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform6, object.nodeUniform6, 0.17 ) * nodeConst3 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform11 ) ) * normalize( nodeConst4 ) ) + nodeConst4 );
		let nodeConst6 = ( nodeConst5 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst7 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform5, object.nodeUniform5, 0.17 ) * nodeConst5 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform12 ) ) * normalize( nodeConst6 ) ) + nodeConst6 );
		let nodeConst8 = length( nodeConst7 );
		let nodeConst9 = ( fract( ( ( ( ( ( ( ( fn83( vec2<f32>( ( nodeConst8 * object.nodeUniform13 ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * object.nodeUniform14 ) + nodeConst8 ) * ( 1.0 / object.nodeUniform15 ) ) ) * object.nodeUniform16 );
		let nodeConst10 = ( 0.0 + ( ( ( nodeConst9 - 0.0 ) / ( object.nodeUniform17 - 0.0 ) ) * ( 1.0 - 0.0 ) ) );
		nodeVar0 = nodeConst10;

	}


	if ( true ) {


		if ( true ) {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar4 = max( min( nodeConst1, object.nodeUniform10 ), 0.0 );

		} else {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar4 = nodeConst1;

		}

		let nodeConst2 = ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst3 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform7, object.nodeUniform7, object.nodeUniform8 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( nodeVar4 ) ) * normalize( nodeConst2 ) ) + nodeConst2 );
		let nodeConst4 = ( nodeConst3 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst5 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform6, object.nodeUniform6, 0.17 ) * nodeConst3 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform11 ) ) * normalize( nodeConst4 ) ) + nodeConst4 );
		let nodeConst6 = ( nodeConst5 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst7 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform5, object.nodeUniform5, 0.17 ) * nodeConst5 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform12 ) ) * normalize( nodeConst6 ) ) + nodeConst6 );
		let nodeConst8 = length( nodeConst7 );
		let nodeConst9 = ( fract( ( ( ( ( ( ( ( fn83( vec2<f32>( ( nodeConst8 * object.nodeUniform13 ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * object.nodeUniform14 ) + nodeConst8 ) * ( 1.0 / object.nodeUniform15 ) ) ) * object.nodeUniform16 );
		let nodeConst11 = ( 1.0 + ( ( ( nodeConst9 - object.nodeUniform17 ) / ( 1.0 - object.nodeUniform17 ) ) * ( 0.0 - 1.0 ) ) );
		nodeVar3 = max( min( nodeConst11, 0.0 ), 1.0 );

	} else {


		if ( true ) {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar5 = max( min( nodeConst1, object.nodeUniform10 ), 0.0 );

		} else {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar5 = nodeConst1;

		}

		let nodeConst2 = ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst3 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform7, object.nodeUniform7, object.nodeUniform8 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( nodeVar5 ) ) * normalize( nodeConst2 ) ) + nodeConst2 );
		let nodeConst4 = ( nodeConst3 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst5 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform6, object.nodeUniform6, 0.17 ) * nodeConst3 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform11 ) ) * normalize( nodeConst4 ) ) + nodeConst4 );
		let nodeConst6 = ( nodeConst5 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst7 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform5, object.nodeUniform5, 0.17 ) * nodeConst5 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform12 ) ) * normalize( nodeConst6 ) ) + nodeConst6 );
		let nodeConst8 = length( nodeConst7 );
		let nodeConst9 = ( fract( ( ( ( ( ( ( ( fn83( vec2<f32>( ( nodeConst8 * object.nodeUniform13 ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * object.nodeUniform14 ) + nodeConst8 ) * ( 1.0 / object.nodeUniform15 ) ) ) * object.nodeUniform16 );
		let nodeConst11 = ( 1.0 + ( ( ( nodeConst9 - object.nodeUniform17 ) / ( 1.0 - object.nodeUniform17 ) ) * ( 0.0 - 1.0 ) ) );
		nodeVar3 = nodeConst11;

	}

	let nodeConst12 = mix( object.nodeUniform1, object.nodeUniform2, ( ( smoothstep( ( - nodeConst0 ), nodeConst0, ( min( nodeVar0, nodeVar3 ) - 0.5 ) ) * 0.5 ) + 0.5 ) );

	if ( true ) {


		if ( true ) {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar7 = max( min( nodeConst1, object.nodeUniform10 ), 0.0 );

		} else {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar7 = nodeConst1;

		}

		let nodeConst2 = ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst3 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform7, object.nodeUniform7, object.nodeUniform8 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( nodeVar7 ) ) * normalize( nodeConst2 ) ) + nodeConst2 );
		let nodeConst4 = ( nodeConst3 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst5 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform6, object.nodeUniform6, 0.17 ) * nodeConst3 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform11 ) ) * normalize( nodeConst4 ) ) + nodeConst4 );
		let nodeConst13 = ( nodeConst5 * vec3<f32>( ( object.nodeUniform18 / 50.0 ) ) );
		let nodeConst14 = ( nodeConst13 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst15 = ( object.nodeUniform19 / max( ( length( v_positionView ) * 10.0 ), 1.0 ) );
		let nodeConst16 = ( 0.0 + ( ( ( voronoi3d( vec3<f32>( ( ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( 0.1, 0.1, 1.77 ) * nodeConst13 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( ( object.nodeUniform18 / 1000.0 ) ) ) * normalize( nodeConst14 ) ) + nodeConst14 ).xy * vec2<f32>( 75.0 ) ), 0.0 ), 0.5, 1.0 ) - nodeConst15 ) / ( ( nodeConst15 + 0.21 ) - nodeConst15 ) ) * ( 1.0 - 0.0 ) ) );
		nodeVar6 = max( min( nodeConst16, 1.0 ), 0.0 );

	} else {


		if ( true ) {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar8 = max( min( nodeConst1, object.nodeUniform10 ), 0.0 );

		} else {

			let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
			nodeVar8 = nodeConst1;

		}

		let nodeConst2 = ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst3 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform7, object.nodeUniform7, object.nodeUniform8 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( nodeVar8 ) ) * normalize( nodeConst2 ) ) + nodeConst2 );
		let nodeConst4 = ( nodeConst3 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst5 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform6, object.nodeUniform6, 0.17 ) * nodeConst3 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform11 ) ) * normalize( nodeConst4 ) ) + nodeConst4 );
		let nodeConst13 = ( nodeConst5 * vec3<f32>( ( object.nodeUniform18 / 50.0 ) ) );
		let nodeConst14 = ( nodeConst13 * vec3<f32>( 1.0, 1.0, 0.0 ) );
		let nodeConst15 = ( object.nodeUniform19 / max( ( length( v_positionView ) * 10.0 ), 1.0 ) );
		let nodeConst16 = ( 0.0 + ( ( ( voronoi3d( vec3<f32>( ( ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( 0.1, 0.1, 1.77 ) * nodeConst13 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( ( object.nodeUniform18 / 1000.0 ) ) ) * normalize( nodeConst14 ) ) + nodeConst14 ).xy * vec2<f32>( 75.0 ) ), 0.0 ), 0.5, 1.0 ) - nodeConst15 ) / ( ( nodeConst15 + 0.21 ) - nodeConst15 ) ) * ( 1.0 - 0.0 ) ) );
		nodeVar6 = nodeConst16;

	}

	let nodeConst17 = ( ( vec3<f32>( ( 1.0 - 0.407 ) ) * nodeConst12 ) + ( vec3<f32>( 0.407 ) * ( ( ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst12 ) * vec3<f32>( nodeVar6 ) ) * nodeConst12 ) + ( nodeConst12 * ( vec3<f32>( 1.0, 1.0, 1.0 ) - ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - vec3<f32>( nodeVar6 ) ) * ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst12 ) ) ) ) ) ) );

	if ( true ) {

		let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
		nodeVar9 = max( min( nodeConst1, object.nodeUniform10 ), 0.0 );

	} else {

		let nodeConst1 = ( 0.0 + ( ( ( length( ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) ) ) - 0.0 ) / ( 1.0 - 0.0 ) ) * ( object.nodeUniform10 - 0.0 ) ) );
		nodeVar9 = nodeConst1;

	}

	let nodeConst2 = ( ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz * vec3<f32>( 1.0, 1.0, 0.0 ) );
	let nodeConst3 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform7, object.nodeUniform7, object.nodeUniform8 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( nodeVar9 ) ) * normalize( nodeConst2 ) ) + nodeConst2 );
	let nodeConst4 = ( nodeConst3 * vec3<f32>( 1.0, 1.0, 0.0 ) );
	let nodeConst5 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform6, object.nodeUniform6, 0.17 ) * nodeConst3 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform11 ) ) * normalize( nodeConst4 ) ) + nodeConst4 );
	let nodeConst6 = ( nodeConst5 * vec3<f32>( 1.0, 1.0, 0.0 ) );
	let nodeConst7 = ( ( ( ( ( ( ( ( fn86( ( ( vec3<f32>( object.nodeUniform5, object.nodeUniform5, 0.17 ) * nodeConst5 ) * vec3<f32>( 2.4000000000000004 ) ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform12 ) ) * normalize( nodeConst6 ) ) + nodeConst6 );
	let nodeConst18 = ( clamp( ( ( atan2( nodeConst7.y, nodeConst7.x ) / 6.283185307179586 ) + 0.5 ), 0.0, 1.0 ) * ( 6.283185307179586 * 3.0 ) );
	let nodeConst19 = ( ( ( ( fn84( ( ( vec3<f32>( 0.1, 1.19, 0.05 ) * vec3<f32>( sin( nodeConst18 ), length( nodeConst7 ), ( cos( nodeConst18 ) * ( object.nodeUniform9 * vec4<f32>( positionLocal, 1.0 ) ).xyz.z ) ) ) * vec3<f32>( object.nodeUniform20 ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 );
	DiffuseColor = vec4<f32>( ( ( ( vec3<f32>( ( 1.0 - object.nodeUniform0 ) ) * nodeConst17 ) + ( vec3<f32>( object.nodeUniform0 ) * ( ( ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst17 ) * vec3<f32>( nodeConst19 ) ) * nodeConst17 ) + ( nodeConst17 * ( vec3<f32>( 1.0, 1.0, 1.0 ) - ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - vec3<f32>( nodeConst19 ) ) * ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst17 ) ) ) ) ) ) ) * vec3<f32>( 1.0 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform21 );
	DiffuseColor.w = 1.0;
	Metalness = object.nodeUniform22;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst20 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform23, 0.045 ) + max( max( nodeConst20.x, nodeConst20.y ), nodeConst20.z ) ), 1.0 );
	IOR = object.nodeUniform25;
	let nodeConst21 = ( ( IOR - 1.0 ) / ( IOR + 1.0 ) );
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst21 * nodeConst21 ) ) * object.nodeUniform26 ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( object.nodeUniform27 ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( object.nodeUniform27, 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform22 ) ) );
	Clearcoat = object.nodeUniform28;
	let nodeConst22 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	ClearcoatRoughness = min( ( max( object.nodeUniform29, 0.045 ) + max( max( nodeConst22.x, nodeConst22.y ), nodeConst22.z ) ), 1.0 );
	EmissiveColor = ( object.nodeUniform30 * vec3<f32>( object.nodeUniform31 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	clearcoatRadiance = vec3<f32>( 0.0, 0.0, 0.0 );
	clearcoatSpecularDirect = vec3<f32>( 0.0, 0.0, 0.0 );
	clearcoatSpecularIndirect = vec3<f32>( 0.0, 0.0, 0.0 );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst23 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar10 = textureSampleLevel( nodeUniform32, nodeUniform32_sampler, nodeConst23, 0.0 ).xy;
	let dfg = nodeVar10;
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst24 = normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz );
	let nodeConst25 = ( object.nodeUniform34 * vec4<f32>( nodeConst24, 1.0 ) );
	let nodeConst26 = clamp( Roughness, 0.0, 1.0 );
	nodeVar11 = textureSampleLevel( nodeUniform33, nodeUniform33_sampler, vec3<f32>( ( - nodeConst25.x ), nodeConst25.yz ), ( ( object.nodeUniform36 * nodeConst26 ) * ( 2.0 - nodeConst26 ) ) );
	radiance = ( radiance + ( nodeVar11.xyz * vec3<f32>( object.nodeUniform37 ) ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst27 = ( object.nodeUniform34 * vec4<f32>( normalWorld, 1.0 ) );
	let nodeConst28 = clamp( 1.0, 0.0, 1.0 );
	nodeVar12 = textureSampleLevel( nodeUniform33, nodeUniform33_sampler, vec3<f32>( ( - nodeConst27.x ), nodeConst27.yz ), ( ( object.nodeUniform36 * nodeConst28 ) * ( 2.0 - nodeConst28 ) ) );
	irradiance = ( irradiance + ( ( nodeVar12.xyz * vec3<f32>( 3.141592653589793 ) ) * vec3<f32>( object.nodeUniform37 ) ) );
	clearcoatNormalView = NORMAL_normalView;
	let nodeConst29 = normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), clearcoatNormalView ), clearcoatNormalView, ( ( ( ClearcoatRoughness * ClearcoatRoughness ) * ClearcoatRoughness ) * ClearcoatRoughness ) ) ), 0.0 ) ).xyz );
	let nodeConst30 = ( object.nodeUniform34 * vec4<f32>( nodeConst29, 1.0 ) );
	let nodeConst31 = clamp( ClearcoatRoughness, 0.0, 1.0 );
	nodeVar13 = textureSampleLevel( nodeUniform33, nodeUniform33_sampler, vec3<f32>( ( - nodeConst30.x ), nodeConst30.yz ), ( ( object.nodeUniform36 * nodeConst31 ) * ( 2.0 - nodeConst31 ) ) );
	clearcoatRadiance = ( clearcoatRadiance + ( nodeVar13.xyz * vec3<f32>( object.nodeUniform37 ) ) );
	nodeVar14 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar14 );
	let nodeConst32 = vec2<f32>( ClearcoatRoughness, clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar15 = textureSampleLevel( nodeUniform32, nodeUniform32_sampler, nodeConst32, 0.0 ).xy;
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect + ( clearcoatRadiance * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( nodeVar15.x ) ) + vec3<f32>( ( 1.0 * nodeVar15.y ) ) ) ) );
	nodeVar16 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar16 );
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( ClearcoatRoughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	let nodeConst33 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst33 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst33 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst33 ) ), vec3<f32>( nodeConst33 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst34 = clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst35 = exp2( ( ( ( nodeConst34 * -5.55473 ) - 6.98316 ) * nodeConst34 ) );
	outgoingLight = ( ( outgoingLight * ( vec3<f32>( 1.0 ) - ( vec3<f32>( Clearcoat ) * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst35 ) ) ) + vec3<f32>( ( 1.0 * nodeConst35 ) ) ) ) ) ) + ( ( clearcoatSpecularDirect + clearcoatSpecularIndirect ) * vec3<f32>( Clearcoat ) ) );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
