/* tslint:disable */
/* eslint-disable */

export class LiquidGlass {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    add(x: number, y: number, w: number, h: number, material: string): number;
    add_layered(x: number, y: number, w: number, h: number, material: string, z: number): number;
    add_to_container(container: number, x: number, y: number, w: number, h: number, material: string): number;
    begin_container(spacing: number, z: number): number;
    frame(dt: number): boolean;
    static new(canvas: HTMLCanvasElement, width: number, height: number): Promise<LiquidGlass>;
    /**
     * Resize the surface and the content texture together.
     */
    resize(width: number, height: number): void;
    /**
     * Upload a new backdrop (RGBA8, surface-sized) for the glass to refract.
     *
     * Without a real image behind it the glass has nothing to bend, so this
     * is the difference between "a blur over a void" and Liquid Glass.
     */
    set_content_pixels(pixels: Uint8Array | number[]): void;
    set_dark(dark: boolean): void;
    set_pointer(x: number, y: number): void;
    set_pressed(pressed: boolean, x: number, y: number): void;
    set_transparency(t: number): void;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_liquidglass_free: (a: number, b: number) => void;
    readonly liquidglass_add: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => number;
    readonly liquidglass_add_layered: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly liquidglass_add_to_container: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly liquidglass_begin_container: (a: number, b: number, c: number) => number;
    readonly liquidglass_frame: (a: number, b: number) => [number, number, number];
    readonly liquidglass_new: (a: any, b: number, c: number) => any;
    readonly liquidglass_resize: (a: number, b: number, c: number) => [number, number];
    readonly liquidglass_set_content_pixels: (a: number, b: number, c: number) => [number, number];
    readonly liquidglass_set_dark: (a: number, b: number) => void;
    readonly liquidglass_set_pointer: (a: number, b: number, c: number) => void;
    readonly liquidglass_set_pressed: (a: number, b: number, c: number, d: number) => void;
    readonly liquidglass_set_transparency: (a: number, b: number) => void;
    readonly wasm_bindgen_a8e1139daaf392c4___convert__closures_____invoke___js_sys_81272d6e00e3d0cb___Function_fn_wasm_bindgen_a8e1139daaf392c4___JsValue_____wasm_bindgen_a8e1139daaf392c4___sys__Undefined___js_sys_81272d6e00e3d0cb___Function_fn_wasm_bindgen_a8e1139daaf392c4___JsValue_____wasm_bindgen_a8e1139daaf392c4___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_a8e1139daaf392c4___convert__closures_____invoke___wasm_bindgen_a8e1139daaf392c4___JsValue__core_6a51abefd5362b2___result__Result_____wasm_bindgen_a8e1139daaf392c4___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_a8e1139daaf392c4___convert__closures_____invoke___wasm_bindgen_a8e1139daaf392c4___sys__JsNullable_wgpu_7f8554e38da837bc___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_6a51abefd5362b2___result__Result_____wasm_bindgen_a8e1139daaf392c4___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_a8e1139daaf392c4___convert__closures_____invoke___wasm_bindgen_a8e1139daaf392c4___sys__JsNullable_wgpu_7f8554e38da837bc___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_6a51abefd5362b2___result__Result_____wasm_bindgen_a8e1139daaf392c4___JsError___true__15: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_a8e1139daaf392c4___convert__closures_____invoke___wasm_bindgen_a8e1139daaf392c4___sys__JsNullable_wgpu_7f8554e38da837bc___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_6a51abefd5362b2___result__Result_____wasm_bindgen_a8e1139daaf392c4___JsError___true__16: (a: number, b: number, c: any) => [number, number];
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
