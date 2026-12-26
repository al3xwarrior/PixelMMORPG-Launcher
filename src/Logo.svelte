<script lang="ts">
	import about from './logo/Layers.json';

	// Drawn by Models/Logo/draw.py, each moving part with its frames in a row. The game has the same ones.
	const pictures = import.meta.glob<string>('./logo/*.png', { eager: true, import: 'default', query: '?url' });
	const layers = Object.entries(about.layers).map(([name, { at, size, frames }]) => ({ picture: pictures[`./logo/${name}.png`], at, size, frames }));
	const [wide, high] = about.size;
	const loop = about.frames / about.fps;
</script>

<div class="logo" role="img" aria-label="Veywind" style:width="{wide}px" style:height="{high}px" style:--loop="{loop}s">
	{#each layers as { picture, at, size, frames }}
		<i class={{ moving: frames > 1 }} style:background-image="url({picture})" style:left="{at[0]}px" style:top="{at[1]}px" style:width="{size[0]}px" style:height="{size[1]}px" style:--end="{-size[0] * frames}px" style:animation-timing-function="steps({frames})"></i>
	{/each}
</div>

<style>
	.logo { position: relative; }
	i { position: absolute; image-rendering: pixelated; }
	.moving { animation: play var(--loop) infinite; }
	@keyframes play { to { background-position-x: var(--end); } }
	@media (prefers-reduced-motion: reduce) { .moving { animation: none; } }
</style>
