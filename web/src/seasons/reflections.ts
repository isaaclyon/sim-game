// Streetlights mirrored in wet streets: a streak from under each lamp towards whoever looks, broken up
// by the rough of the road. Instanced by the same poses as the lamps. Display only.
import * as THREE from 'three';
import { RELIEF_GLSL, reliefUniforms } from '../relief.ts';
import { seasonUniforms } from './dress.ts';

/** One lamp's streak; `arm` and `height` say where its light hangs over the post. */
export function streakMaterial(arm: number, height: number, level: { value: number }) {
  return new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    blending: THREE.AdditiveBlending,
    uniforms: { ...reliefUniforms, seasonTime: seasonUniforms.seasonTime, level },
    vertexShader: `${RELIEF_GLSL}
      uniform float level;
      varying vec2 vAcross, vGround;
      varying float vBright;
      void main() {
        vec3 lamp = (modelMatrix * instanceMatrix * vec4(${arm.toFixed(1)}, 0.0, 0.0, 1.0)).xyz;
        float ground = landLift(vec2(lamp.x, -lamp.z));
        vec2 to = cameraPosition.xz - lamp.xz;
        float away = length(to);
        float above = max(cameraPosition.y - ground, 0.5);
        vec2 ahead = to / max(away, 0.01);
        // Where a mirror would show it, and how far a rough road draws that out.
        float middle = min(away * ${height.toFixed(1)} / (above + ${height.toFixed(1)}), 9.0);
        float low = away / length(vec2(away, above));
        float half_ = mix(2.4, 11.0, low * low);
        vec2 at = lamp.xz + ahead * (middle + position.y * half_)
          + vec2(-ahead.y, ahead.x) * position.x * mix(1.8, 1.3, low);
        vAcross = position.xy;
        vGround = at;
        vBright = level * mix(0.35, 1.0, low);
        gl_Position = projectionMatrix * viewMatrix * vec4(at.x, landLift(vec2(at.x, -at.y)) + 0.05, at.y, 1.0);
      }`,
    fragmentShader: `uniform float seasonTime;
      varying vec2 vAcross, vGround;
      varying float vBright;
      float grain(vec2 p) { return fract(sin(dot(floor(p), vec2(12.9898, 78.233))) * 43758.5453); }
      float rough(vec2 p) {
        vec2 f = fract(p); f *= f * (3.0 - 2.0 * f);
        return mix(mix(grain(p), grain(p + vec2(1.0, 0.0)), f.x),
          mix(grain(p + vec2(0.0, 1.0)), grain(p + 1.0), f.x), f.y);
      }
      void main() {
        // Brightest in the middle, and gone well before its ends.
        float edge = max(0.0, exp(-5.0 * vAcross.x * vAcross.x - 4.2 * vAcross.y * vAcross.y) - 0.015);
        float ripple = 0.12 + 0.88 * smoothstep(0.3, 0.72, rough(vGround * 1.7 + seasonTime * 0.6) * 0.6 + rough(vGround * 4.3) * 0.4);
        gl_FragColor = vec4(vec3(0.95, 0.5, 0.17) * edge * edge * ripple * vBright * 1.1, 1.0);
        #include <colorspace_fragment>
      }`,
  });
}

/** A square from -1 to 1, laid out by the shader. */
export const STREAK = () => new THREE.PlaneGeometry(2, 2);
