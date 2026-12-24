target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.Texture2D<vector<float, 4> >" = type { <4 x float> }
%struct.SamplerState = type { i32 }
%day = type { [5 x i32] }
%struct.Item = type { [5 x i32] }
%"class.RWStructuredBuffer<Item>" = type { %struct.Item }
%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%globalParams = type { [1 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }
%dx.types.CBufRet.f32 = type { float, float, float, float }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #2

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

define void @main() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 1, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %6 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %7 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %8 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %9 = uitofp i32 %7 to float
  %10 = uitofp i32 %8 to float
  %11 = fmul fast float %9, 2.500000e-01
  %12 = fmul fast float %10, 2.500000e-01
  %13 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %1, %dx.types.Handle %2, float %11, float %12, float undef, float undef, i32 0, i32 0, i32 undef, float 0.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %14 = extractvalue %dx.types.ResRet.f32 %13, 0
  %15 = extractvalue %dx.types.ResRet.f32 %13, 1
  %16 = extractvalue %dx.types.ResRet.f32 %13, 2
  %17 = extractvalue %dx.types.ResRet.f32 %13, 3
  %18 = fmul fast float %14, 5.000000e-01
  %19 = fmul fast float %15, 5.000000e-01
  %20 = fmul fast float %16, 5.000000e-01
  %21 = fmul fast float %17, 5.000000e-01
  %22 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %3, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %23 = extractvalue %dx.types.CBufRet.i32 %22, 0
  %24 = icmp eq i32 %23, 7
  br i1 %24, label %25, label %30

; <label>:25                                      ; preds = %0
  %26 = fadd fast float %18, 0.000000e+00
  %27 = fadd fast float %19, 0.000000e+00
  %28 = fadd fast float %20, 0.000000e+00
  %29 = fadd fast float %21, 0.000000e+00
  br label %30

; <label>:30                                      ; preds = %25, %0
  %31 = phi float [ %18, %0 ], [ %26, %25 ]
  %32 = phi float [ %19, %0 ], [ %27, %25 ]
  %33 = phi float [ %20, %0 ], [ %28, %25 ]
  %34 = phi float [ %21, %0 ], [ %29, %25 ]
  %35 = icmp eq i32 %23, 1
  br i1 %35, label %36, label %41

; <label>:36                                      ; preds = %30
  %37 = fadd fast float %31, 0.000000e+00
  %38 = fadd fast float %32, 0.000000e+00
  %39 = fadd fast float %33, 0.000000e+00
  %40 = fadd fast float %34, 0.000000e+00
  br label %41

; <label>:41                                      ; preds = %36, %30
  %42 = phi float [ %31, %30 ], [ %37, %36 ]
  %43 = phi float [ %32, %30 ], [ %38, %36 ]
  %44 = phi float [ %33, %30 ], [ %39, %36 ]
  %45 = phi float [ %34, %30 ], [ %40, %36 ]
  %46 = icmp eq i32 %23, 2
  br i1 %46, label %47, label %52

; <label>:47                                      ; preds = %41
  %48 = fadd fast float %42, 0.000000e+00
  %49 = fadd fast float %43, 0.000000e+00
  %50 = fadd fast float %44, 0.000000e+00
  %51 = fadd fast float %45, 0.000000e+00
  br label %52

; <label>:52                                      ; preds = %47, %41
  %53 = phi float [ %42, %41 ], [ %48, %47 ]
  %54 = phi float [ %43, %41 ], [ %49, %47 ]
  %55 = phi float [ %44, %41 ], [ %50, %47 ]
  %56 = phi float [ %45, %41 ], [ %51, %47 ]
  %57 = icmp eq i32 %23, 3
  br i1 %57, label %58, label %63

; <label>:58                                      ; preds = %52
  %59 = fadd fast float %53, 0.000000e+00
  %60 = fadd fast float %54, 0.000000e+00
  %61 = fadd fast float %55, 0.000000e+00
  %62 = fadd fast float %56, 0.000000e+00
  br label %63

; <label>:63                                      ; preds = %58, %52
  %64 = phi float [ %53, %52 ], [ %59, %58 ]
  %65 = phi float [ %54, %52 ], [ %60, %58 ]
  %66 = phi float [ %55, %52 ], [ %61, %58 ]
  %67 = phi float [ %56, %52 ], [ %62, %58 ]
  %68 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %4, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %69 = extractvalue %dx.types.CBufRet.f32 %68, 0
  %70 = extractvalue %dx.types.CBufRet.f32 %68, 1
  %71 = extractvalue %dx.types.CBufRet.f32 %68, 2
  %72 = extractvalue %dx.types.CBufRet.f32 %68, 3
  %73 = fadd fast float %64, %69
  %74 = fadd fast float %65, %70
  %75 = fadd fast float %66, %71
  %76 = fadd fast float %67, %72
  %77 = icmp eq i32 %23, 4
  br i1 %77, label %78, label %83

; <label>:78                                      ; preds = %63
  %79 = fadd fast float %73, 0.000000e+00
  %80 = fadd fast float %74, 0.000000e+00
  %81 = fadd fast float %75, 0.000000e+00
  %82 = fadd fast float %76, 0.000000e+00
  br label %83

; <label>:83                                      ; preds = %78, %63
  %84 = phi float [ %73, %63 ], [ %79, %78 ]
  %85 = phi float [ %74, %63 ], [ %80, %78 ]
  %86 = phi float [ %75, %63 ], [ %81, %78 ]
  %87 = phi float [ %76, %63 ], [ %82, %78 ]
  %88 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %1, i32 1, i32 %7, i32 %8, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %89 = extractvalue %dx.types.ResRet.f32 %88, 0
  %90 = extractvalue %dx.types.ResRet.f32 %88, 1
  %91 = extractvalue %dx.types.ResRet.f32 %88, 2
  %92 = extractvalue %dx.types.ResRet.f32 %88, 3
  %93 = fadd fast float %84, %89
  %94 = fadd fast float %85, %90
  %95 = fadd fast float %86, %91
  %96 = fadd fast float %87, %92
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %5, i32 %7, i32 16, i32 1, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %6, i32 %7, i32 0, float %93, float %94, float %95, float %96, i8 15)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!18}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{!5, !8, !13, !16}
!5 = !{!6}
!6 = !{i32 0, %"class.Texture2D<vector<float, 4> >"* undef, !"grass", i32 0, i32 0, i32 1, i32 2, i32 0, !7}
!7 = !{i32 0, i32 9}
!8 = !{!9, !11}
!9 = !{i32 0, %"class.RWStructuredBuffer<Item>"* undef, !"items", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 20}
!11 = !{i32 1, %"class.RWStructuredBuffer<vector<float, 4> >"* undef, !"colors", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !12}
!12 = !{i32 1, i32 16}
!13 = !{!14, !15}
!14 = !{i32 0, %day* undef, !"day", i32 0, i32 1, i32 1, i32 20, null}
!15 = !{i32 1, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 4, null}
!16 = !{!17}
!17 = !{i32 0, %struct.SamplerState* undef, !"near", i32 0, i32 0, i32 1, i32 0, null}
!18 = !{void ()* @main, !"main", null, !4, !19}
!19 = !{i32 0, i64 16, i32 4, !20}
!20 = !{i32 4, i32 4, i32 1}
