import { ClassicPlayerModel, SlimPlayerModel } from '@modrinth/assets'
import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'

import type { SkinModel } from '@/helpers/skins'
import {
	BACKGROUNDS,
	type BackgroundPreset,
	type CameraPreset,
	type LightingPreset,
	type PosePreset,
	poseRotations,
} from './skin-media'

const FLOOR_Y = -1.14

function disposeModel(scene: THREE.Object3D) {
	const materials = new Set<THREE.Material>()
	const geometries = new Set<THREE.BufferGeometry>()
	scene.traverse((node) => {
		const mesh = node as THREE.Mesh
		if (!mesh.isMesh) return
		geometries.add(mesh.geometry)
		for (const mat of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
			materials.add(mat)
		}
	})
	const textures = new Set<THREE.Texture>()
	for (const material of materials) {
		for (const value of Object.values(material)) {
			if (value instanceof THREE.Texture) textures.add(value)
		}
		material.dispose()
	}
	for (const texture of textures) texture.dispose()
	for (const geometry of geometries) geometry.dispose()
}

function gradientTexture(colors: readonly [string, string]) {
	const canvas = document.createElement('canvas')
	canvas.width = 16
	canvas.height = 512
	const ctx = canvas.getContext('2d')!
	const gradient = ctx.createLinearGradient(0, 0, 0, canvas.height)
	gradient.addColorStop(0, colors[0])
	gradient.addColorStop(1, colors[1])
	ctx.fillStyle = gradient
	ctx.fillRect(0, 0, canvas.width, canvas.height)
	const texture = new THREE.CanvasTexture(canvas)
	texture.colorSpace = THREE.SRGBColorSpace
	return texture
}

export class SkinMediaRenderer {
	readonly renderer: THREE.WebGLRenderer
	readonly controls: OrbitControls
	readonly camera = new THREE.PerspectiveCamera(36, 1, 0.05, 100)
	readonly scene = new THREE.Scene()
	private readonly turntable = new THREE.Group()
	private readonly texture: THREE.CanvasTexture
	private readonly material: THREE.MeshLambertMaterial
	private readonly outerMaterial: THREE.MeshLambertMaterial
	private readonly hemi = new THREE.HemisphereLight(0xfff5ff, 0x796687, 2)
	private readonly key = new THREE.DirectionalLight(0xffffff, 1.4)
	private readonly rim = new THREE.DirectionalLight(0xb794f4, 0.6)
	private readonly floor = new THREE.Mesh(
		new THREE.PlaneGeometry(200, 200),
		new THREE.ShadowMaterial({ opacity: 0.32 }),
	)
	private readonly label = new THREE.Sprite(new THREE.SpriteMaterial({ transparent: true }))
	private backgroundTexture?: THREE.Texture
	private labelTexture?: THREE.Texture
	private player?: THREE.Object3D
	private request = 0
	private closed = false
	private currentPose: PosePreset = 'stand'
	private currentCamera: CameraPreset = 'front'
	private currentBackground: BackgroundPreset = 'violet'
	private bounds = new THREE.Box3()
	private floorEnabled = true

	constructor(canvas: HTMLCanvasElement, skin: HTMLCanvasElement) {
		this.renderer = new THREE.WebGLRenderer({
			canvas,
			alpha: true,
			antialias: true,
			preserveDrawingBuffer: true,
		})
		this.renderer.outputColorSpace = THREE.SRGBColorSpace
		this.renderer.setClearColor(0x000000, 0)
		this.renderer.shadowMap.enabled = true
		this.renderer.shadowMap.type = THREE.PCFSoftShadowMap
		this.renderer.setPixelRatio(1)
		this.texture = new THREE.CanvasTexture(skin)
		this.texture.flipY = false
		this.texture.colorSpace = THREE.SRGBColorSpace
		this.texture.magFilter = this.texture.minFilter = THREE.NearestFilter
		this.texture.generateMipmaps = false
		this.material = new THREE.MeshLambertMaterial({
			map: this.texture,
			side: THREE.DoubleSide,
		})
		this.outerMaterial = new THREE.MeshLambertMaterial({
			map: this.texture,
			transparent: true,
			alphaTest: 0.0001,
			depthWrite: false,
			side: THREE.FrontSide,
		})
		this.key.position.set(3.2, 5, 4)
		this.key.castShadow = true
		this.key.shadow.mapSize.set(1024, 1024)
		this.key.shadow.camera.left = -3
		this.key.shadow.camera.right = 3
		this.key.shadow.camera.top = 3
		this.key.shadow.camera.bottom = -3
		this.key.shadow.normalBias = 0.025
		this.key.shadow.bias = -0.0005
		this.rim.position.set(-3, 1.6, -2.5)
		this.floor.rotation.x = -Math.PI / 2
		this.floor.position.y = FLOOR_Y
		this.floor.receiveShadow = true
		this.label.position.set(0, FLOOR_Y - 0.17, 0)
		this.label.visible = false
		this.label.material.depthTest = false
		this.scene.add(this.turntable, this.hemi, this.key, this.rim, this.floor, this.label)
		this.camera.position.set(1.7, 0.65, 4.5)
		this.controls = new OrbitControls(this.camera, canvas)
		this.controls.enablePan = true
		this.controls.minDistance = 1.2
		this.controls.maxDistance = 16
		this.controls.addEventListener('change', () => this.draw())
		this.controls.update()
		this.setBackground('violet')
	}

	async setModel(variant: SkinModel, skin: HTMLCanvasElement) {
		const request = ++this.request
		this.texture.image = skin
		this.texture.needsUpdate = true
		const placeholder = skin.toDataURL()
		const loader = new GLTFLoader(
			new THREE.LoadingManager().setURLModifier((url) =>
				/(?:^|\/)(?:steve\.png|sunny\.png|cape)$/.test(url) ? placeholder : url,
			),
		)
		const next = (await loader.loadAsync(variant === 'SLIM' ? SlimPlayerModel : ClassicPlayerModel))
			.scene
		if (this.closed || request !== this.request) {
			disposeModel(next)
			return false
		}
		// Keep the rig pivots from the bundled Blockbench model. Replace its sample texture.
		const unusedMaterials = new Set<THREE.Material>()
		const unusedTextures = new Set<THREE.Texture>()
		const capes: THREE.Object3D[] = []
		next.traverse((node) => {
			const mesh = node as THREE.Mesh
			if (!mesh.isMesh) return
			for (const mat of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
				unusedMaterials.add(mat)
				for (const value of Object.values(mat)) {
					if (value instanceof THREE.Texture) unusedTextures.add(value)
				}
			}
			if (mesh.name.toLowerCase().startsWith('cape')) {
				capes.push(mesh)
				return
			}
			const outer = mesh.name.endsWith('_Layer')
			mesh.material = outer ? this.outerMaterial : this.material
			mesh.castShadow = !outer
			mesh.receiveShadow = false
		})
		for (const cape of capes) {
			;(cape as THREE.Mesh).geometry.dispose()
			cape.removeFromParent()
		}
		for (const mat of unusedMaterials) mat.dispose()
		for (const tex of unusedTextures) tex.dispose()
		// Scale using a straight standing reference, then retain it for all poses.
		for (const [part, angle] of Object.entries(poseRotations('stand'))) {
			next.getObjectByName(part)?.rotation.set(...angle)
		}
		next.updateMatrixWorld(true)
		const height = new THREE.Box3().setFromObject(next).getSize(new THREE.Vector3()).y
		if (height <= 0 || !Number.isFinite(height)) {
			this.disposePlayer(next)
			throw new Error('Empty player model')
		}
		next.scale.setScalar(2.15 / height)
		if (this.player) {
			this.turntable.remove(this.player)
			this.disposePlayer(this.player)
		}
		this.player = next
		this.turntable.add(next)
		this.setPose(this.currentPose)
		this.setCamera(this.currentCamera)
		return true
	}

	private disposePlayer(player: THREE.Object3D) {
		// All visible meshes share the long-lived material and authored skin texture.
		const geometries = new Set<THREE.BufferGeometry>()
		player.traverse((node) => {
			if ((node as THREE.Mesh).isMesh) geometries.add((node as THREE.Mesh).geometry)
		})
		for (const geometry of geometries) geometry.dispose()
	}

	setTexture(skin: HTMLCanvasElement) {
		this.texture.image = skin
		this.texture.needsUpdate = true
		this.draw()
	}

	setPose(pose: PosePreset) {
		this.currentPose = pose
		if (!this.player) return
		for (const [part, angles] of Object.entries(poseRotations(pose))) {
			this.player.getObjectByName(part)?.rotation.set(...angles)
		}
		this.player.position.set(0, 0, 0)
		this.turntable.rotation.y = 0
		this.turntable.updateMatrixWorld(true)
		const bounds = new THREE.Box3().setFromObject(this.player)
		const center = bounds.getCenter(new THREE.Vector3())
		this.player.position.set(-center.x, FLOOR_Y - bounds.min.y, -center.z)
		this.turntable.updateMatrixWorld(true)
		this.bounds.setFromObject(this.player)
		this.draw()
	}

	setSize(width: number, height: number) {
		this.renderer.setSize(width, height, false)
		this.camera.aspect = width / height
		this.camera.updateProjectionMatrix()
		this.draw()
	}

	setCamera(preset: CameraPreset) {
		this.currentCamera = preset
		const height = this.bounds.isEmpty() ? 2.15 : this.bounds.getSize(new THREE.Vector3()).y
		const width = this.bounds.isEmpty()
			? 1.3
			: Math.max(
					this.bounds.getSize(new THREE.Vector3()).x,
					this.bounds.getSize(new THREE.Vector3()).z,
				)
		const center = this.bounds.isEmpty()
			? new THREE.Vector3()
			: this.bounds.getCenter(new THREE.Vector3())
		const halfFov = THREE.MathUtils.degToRad(this.camera.fov / 2)
		const distance =
			Math.max(
				height / (2 * Math.tan(halfFov)),
				width / (2 * Math.tan(halfFov) * this.camera.aspect),
			) *
				1.3 +
			0.55
		this.controls.target.copy(center)
		if (preset === 'portrait') {
			this.controls.target.y += height * 0.29
			this.camera.position.copy(this.controls.target).add(new THREE.Vector3(0.7, 0.14, 2.45))
		} else {
			const azimuth = preset === 'side' ? Math.PI / 2 : preset === 'back' ? Math.PI : 0.34
			this.camera.position
				.copy(center)
				.add(
					new THREE.Vector3(
						Math.sin(azimuth) * distance,
						distance * 0.13,
						Math.cos(azimuth) * distance,
					),
				)
		}
		this.controls.update()
		this.draw()
	}

	setBackground(background: BackgroundPreset) {
		this.currentBackground = background
		this.backgroundTexture?.dispose()
		this.backgroundTexture = undefined
		const colors = BACKGROUNDS.find((item) => item.id === background)?.colors
		if (colors) this.backgroundTexture = gradientTexture(colors)
		this.scene.background = this.backgroundTexture ?? null
		this.floor.visible = this.floorEnabled && background !== 'transparent'
		this.draw()
	}

	setFloor(enabled: boolean) {
		this.floorEnabled = enabled
		this.floor.visible = enabled && this.currentBackground !== 'transparent'
		this.draw()
	}

	setLighting(lighting: LightingPreset) {
		const [hemisphere, key, rim] = {
			soft: [2.4, 0.9, 0.28],
			studio: [1.9, 1.4, 0.65],
			dramatic: [0.95, 2.35, 1.3],
		}[lighting]
		this.hemi.intensity = hemisphere
		this.key.intensity = key
		this.rim.intensity = rim
		this.draw()
	}

	setName(name?: string) {
		this.labelTexture?.dispose()
		this.labelTexture = undefined
		this.label.material.map = null
		const value = name?.trim().slice(0, 48)
		this.label.visible = !!value
		if (value) {
			const canvas = document.createElement('canvas')
			canvas.width = 1024
			canvas.height = 128
			const ctx = canvas.getContext('2d')!
			ctx.font = 'bold 68px monospace'
			ctx.textBaseline = 'middle'
			ctx.textAlign = 'center'
			ctx.fillStyle = '#090b16bb'
			ctx.fillRect(0, 0, canvas.width, canvas.height)
			ctx.fillStyle = '#ffffff'
			ctx.fillText(value, canvas.width / 2, canvas.height / 2, 960)
			this.labelTexture = new THREE.CanvasTexture(canvas)
			this.labelTexture.colorSpace = THREE.SRGBColorSpace
			this.label.material.map = this.labelTexture
			this.label.material.needsUpdate = true
			this.label.scale.set(1.35, 0.17, 1)
		}
		this.draw()
	}

	setAngle(angle: number) {
		this.turntable.rotation.y = angle
		this.draw()
	}

	draw() {
		if (!this.closed) this.renderer.render(this.scene, this.camera)
	}

	async png(): Promise<Blob> {
		this.draw()
		return new Promise((resolve, reject) => {
			this.renderer.domElement.toBlob(
				(blob) => (blob ? resolve(blob) : reject(new Error('PNG encoding failed'))),
				'image/png',
			)
		})
	}

	dispose() {
		if (this.closed) return
		this.closed = true
		this.request++
		this.controls.dispose()
		if (this.player) this.disposePlayer(this.player)
		this.floor.geometry.dispose()
		this.floor.material.dispose()
		this.backgroundTexture?.dispose()
		this.labelTexture?.dispose()
		this.label.material.dispose()
		this.texture.dispose()
		this.material.dispose()
		this.outerMaterial.dispose()
		this.key.shadow.map?.dispose()
		this.renderer.dispose()
	}
}
