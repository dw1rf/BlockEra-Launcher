<script setup lang="ts">
import type { DressCategory } from '@/helpers/skin-dress'
defineProps<{ category: DressCategory }>()
</script>

<template>
	<svg viewBox="0 0 32 42" aria-hidden="true" class="part-diagram">
		<g class="body">
			<rect
				x="11"
				y="2"
				width="10"
				height="10"
				rx="1"
				:class="{ lit: category === 'base' || category === 'head' }"
			/>
			<rect
				x="11"
				y="14"
				width="10"
				height="13"
				rx="1"
				:class="{ lit: category === 'base' || category === 'top' }"
			/>
			<rect
				x="4"
				y="14"
				width="5"
				height="13"
				rx="1"
				:class="{ lit: category === 'base' || category === 'top' }"
			/>
			<rect
				x="23"
				y="14"
				width="5"
				height="13"
				rx="1"
				:class="{ lit: category === 'base' || category === 'top' }"
			/>
			<rect
				x="11"
				y="29"
				width="4.5"
				height="10"
				rx=".7"
				:class="{ lit: category === 'base' || category === 'pants' }"
			/>
			<rect
				x="16.5"
				y="29"
				width="4.5"
				height="10"
				rx=".7"
				:class="{ lit: category === 'base' || category === 'pants' }"
			/>
			<path
				d="M11 35h4.5v4H11zm5.5 0H21v4h-4.5z"
				:class="{ lit: category === 'base' || category === 'shoes' }"
			/>
		</g>
		<g v-if="category === 'accessories'" class="accessory">
			<path d="M10 14h12v3h-5v7h-3v-7h-4z" />
			<path d="M24 7h3v3h3v3h-3v3h-3v-3h-3v-3h3z" />
		</g>
	</svg>
</template>

<style scoped>
.part-diagram {
	width: 27px;
	height: 36px;
}
.body {
	fill: #222b3a;
	stroke: #5e6a84;
	stroke-width: 0.8;
}
.body .lit {
	fill: #ae7cf4;
	stroke: #dabaff;
}
.accessory {
	fill: #c084fc;
	stroke: #e4caff;
	stroke-width: 0.55;
}
</style>
