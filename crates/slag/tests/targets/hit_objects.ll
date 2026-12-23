target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%"class.RWTexture2D<vector<float, 4> >" = type { <4 x float> }
%struct.Path_0 = type { <4 x float>, i32 }
%dx.types.HitObject = type { i8* }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%struct.BuiltInTriangleIntersectionAttributes_0 = type { <2 x float> }
%struct.Ball_0 = type { <3 x float> }

@scene = external constant %dx.types.Handle, align 4
@image = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.dispatchRaysIndex.i32(i32, i8) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare %dx.types.HitObject @dx.op.hitObject_TraceRay.struct.Path_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Path_0*) #2

; Function Attrs: nounwind readnone
declare i1 @dx.op.hitObject_StateScalar.i1(i32, %dx.types.HitObject) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.hitObject_StateScalar.i32(i32, %dx.types.HitObject) #0

; Function Attrs: nounwind
declare void @dx.op.maybeReorderThread(i32, %dx.types.HitObject, i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.hitObject_Invoke.struct.Path_0(i32, %dx.types.HitObject, %struct.Path_0*) #2

; Function Attrs: argmemonly nounwind
declare void @dx.op.hitObject_Attributes.struct.BuiltInTriangleIntersectionAttributes_0(i32, %dx.types.HitObject, %struct.BuiltInTriangleIntersectionAttributes_0*) #3

; Function Attrs: nounwind readnone
declare float @dx.op.hitObject_StateVector.f32(i32, %dx.types.HitObject, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.tertiary.f32(i32, float, float, float) #0

; Function Attrs: argmemonly nounwind
declare void @dx.op.hitObject_Attributes.struct.Ball_0(i32, %dx.types.HitObject, %struct.Ball_0*) #3

; Function Attrs: nounwind
declare void @dx.op.textureStore.f32(i32, %dx.types.Handle, i32, i32, i32, float, float, float, float, i8) #2

define void @start() {
  %1 = alloca %struct.Path_0, align 4
  %2 = load %dx.types.Handle, %dx.types.Handle* @scene, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %2)  ; CreateHandleForLib(Resource)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 16, i32 0 })  ; AnnotateHandle(res,props)
  %5 = alloca %struct.BuiltInTriangleIntersectionAttributes_0, align 4
  %6 = alloca %struct.Ball_0, align 4
  %7 = load %dx.types.Handle, %dx.types.Handle* @image, align 4
  %8 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %7)  ; CreateHandleForLib(Resource)
  %9 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %8, %dx.types.ResourceProperties { i32 4098, i32 1033 })  ; AnnotateHandle(res,props)
  %10 = call i32 @dx.op.dispatchRaysIndex.i32(i32 145, i8 0)  ; DispatchRaysIndex(col)
  %11 = call i32 @dx.op.dispatchRaysIndex.i32(i32 145, i8 1)  ; DispatchRaysIndex(col)
  %12 = getelementptr %struct.Path_0, %struct.Path_0* %1, i32 0, i32 0, i32 0
  store float 0.000000e+00, float* %12, align 4
  %13 = getelementptr %struct.Path_0, %struct.Path_0* %1, i32 0, i32 0, i32 1
  store float 0.000000e+00, float* %13, align 4
  %14 = getelementptr %struct.Path_0, %struct.Path_0* %1, i32 0, i32 0, i32 2
  store float 0.000000e+00, float* %14, align 4
  %15 = getelementptr %struct.Path_0, %struct.Path_0* %1, i32 0, i32 0, i32 3
  store float 0.000000e+00, float* %15, align 4
  %16 = getelementptr %struct.Path_0, %struct.Path_0* %1, i32 0, i32 1
  store i32 0, i32* %16, align 4
  %17 = uitofp i32 %10 to float
  %18 = uitofp i32 %11 to float
  %19 = call %dx.types.HitObject @dx.op.hitObject_TraceRay.struct.Path_0(i32 262, %dx.types.Handle %4, i32 0, i32 255, i32 0, i32 1, i32 0, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0x3F847AE140000000, float %17, float %18, float 1.000000e+00, float 1.000000e+02, %struct.Path_0* %1)  ; HitObject_TraceRay(accelerationStructure,rayFlags,instanceInclusionMask,rayContributionToHitGroupIndex,multiplierForGeometryContributionToHitGroupIndex,missShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %20 = call i1 @dx.op.hitObject_StateScalar.i1(i32 270, %dx.types.HitObject %19)  ; HitObject_IsHit(hitObject)
  br i1 %20, label %21, label %26

; <label>:21                                      ; preds = %0
  %22 = call i32 @dx.op.hitObject_StateScalar.i32(i32 283, %dx.types.HitObject %19)  ; HitObject_InstanceID(hitObject)
  %23 = mul i32 %22, 4
  %24 = call i32 @dx.op.hitObject_StateScalar.i32(i32 281, %dx.types.HitObject %19)  ; HitObject_GeometryIndex(hitObject)
  %25 = add i32 %23, %24
  br label %26

; <label>:26                                      ; preds = %21, %0
  %27 = phi i32 [ 0, %0 ], [ %25, %21 ]
  call void @dx.op.maybeReorderThread(i32 268, %dx.types.HitObject %19, i32 %27, i32 8)  ; MaybeReorderThread(hitObject,coherenceHint,numCoherenceHintBitsFromLSB)
  call void @dx.op.hitObject_Invoke.struct.Path_0(i32 267, %dx.types.HitObject %19, %struct.Path_0* %1)  ; HitObject_Invoke(hitObject,payload)
  %28 = call i1 @dx.op.hitObject_StateScalar.i1(i32 270, %dx.types.HitObject %19)  ; HitObject_IsHit(hitObject)
  br i1 %28, label %29, label %32

; <label>:29                                      ; preds = %26
  %30 = call i32 @dx.op.hitObject_StateScalar.i32(i32 285, %dx.types.HitObject %19)  ; HitObject_HitKind(hitObject)
  %31 = icmp eq i32 %30, 254
  br label %32

; <label>:32                                      ; preds = %29, %26
  %33 = phi i1 [ false, %26 ], [ %31, %29 ]
  br i1 %33, label %34, label %56

; <label>:34                                      ; preds = %32
  %35 = load float, float* %12, align 4
  %36 = load float, float* %13, align 4
  call void @dx.op.hitObject_Attributes.struct.BuiltInTriangleIntersectionAttributes_0(i32 289, %dx.types.HitObject %19, %struct.BuiltInTriangleIntersectionAttributes_0* %5)  ; HitObject_Attributes(hitObject,attributes)
  %37 = getelementptr %struct.BuiltInTriangleIntersectionAttributes_0, %struct.BuiltInTriangleIntersectionAttributes_0* %5, i32 0, i32 0, i32 0
  %38 = load float, float* %37, align 4
  %39 = getelementptr %struct.BuiltInTriangleIntersectionAttributes_0, %struct.BuiltInTriangleIntersectionAttributes_0* %5, i32 0, i32 0, i32 1
  %40 = load float, float* %39, align 4
  %41 = fadd fast float %35, %38
  %42 = fadd fast float %36, %40
  store float %41, float* %12, align 4
  store float %42, float* %13, align 4
  %43 = load float, float* %12, align 4
  %44 = load float, float* %13, align 4
  %45 = load float, float* %14, align 4
  %46 = call float @dx.op.hitObject_StateVector.f32(i32 277, %dx.types.HitObject %19, i32 0)  ; HitObject_ObjectRayOrigin(hitObject,component)
  %47 = call float @dx.op.hitObject_StateVector.f32(i32 277, %dx.types.HitObject %19, i32 1)  ; HitObject_ObjectRayOrigin(hitObject,component)
  %48 = call float @dx.op.hitObject_StateVector.f32(i32 277, %dx.types.HitObject %19, i32 2)  ; HitObject_ObjectRayOrigin(hitObject,component)
  %49 = fmul fast float %46, 1.000000e+00
  %50 = call float @dx.op.tertiary.f32(i32 46, float %47, float 1.000000e+00, float %49)  ; FMad(a,b,c)
  %51 = call float @dx.op.tertiary.f32(i32 46, float %48, float 1.000000e+00, float %50)  ; FMad(a,b,c)
  %52 = call float @dx.op.tertiary.f32(i32 46, float 1.000000e+00, float 1.000000e+00, float %51)  ; FMad(a,b,c)
  %53 = fadd fast float %43, %52
  %54 = fadd fast float %44, %52
  %55 = fadd fast float %45, %52
  store float %53, float* %12, align 4
  store float %54, float* %13, align 4
  store float %55, float* %14, align 4
  br label %66

; <label>:56                                      ; preds = %32
  %57 = call i1 @dx.op.hitObject_StateScalar.i1(i32 270, %dx.types.HitObject %19)  ; HitObject_IsHit(hitObject)
  br i1 %57, label %58, label %65

; <label>:58                                      ; preds = %56
  call void @dx.op.hitObject_Attributes.struct.Ball_0(i32 289, %dx.types.HitObject %19, %struct.Ball_0* %6)  ; HitObject_Attributes(hitObject,attributes)
  %59 = getelementptr %struct.Ball_0, %struct.Ball_0* %6, i32 0, i32 0, i32 0
  %60 = load float, float* %59, align 4
  %61 = getelementptr %struct.Ball_0, %struct.Ball_0* %6, i32 0, i32 0, i32 1
  %62 = load float, float* %61, align 4
  %63 = getelementptr %struct.Ball_0, %struct.Ball_0* %6, i32 0, i32 0, i32 2
  %64 = load float, float* %63, align 4
  store float %60, float* %12, align 4
  store float %62, float* %13, align 4
  store float %64, float* %14, align 4
  br label %65

; <label>:65                                      ; preds = %58, %56
  br label %66

; <label>:66                                      ; preds = %65, %34
  %67 = load float, float* %12, align 4
  %68 = load float, float* %13, align 4
  %69 = load float, float* %14, align 4
  %70 = load float, float* %15, align 4
  call void @dx.op.textureStore.f32(i32 67, %dx.types.Handle %9, i32 %10, i32 %11, i32 undef, float %67, float %68, float %69, float %70, i8 15)  ; TextureStore(srv,coord0,coord1,coord2,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }
attributes #3 = { argmemonly nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.dxrPayloadAnnotations = !{!10}
!dx.entryPoints = !{!13, !15}

!0 = !{!"slag"}
!1 = !{i32 1, i32 9}
!2 = !{!"lib", i32 6, i32 9}
!3 = !{!4, !7, null, null}
!4 = !{!5}
!5 = !{i32 0, %struct.RaytracingAccelerationStructure* bitcast (%dx.types.Handle* @scene to %struct.RaytracingAccelerationStructure*), !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !6}
!6 = !{i32 0, i32 4}
!7 = !{!8}
!8 = !{i32 0, %"class.RWTexture2D<vector<float, 4> >"* bitcast (%dx.types.Handle* @image to %"class.RWTexture2D<vector<float, 4> >"*), !"image", i32 0, i32 0, i32 1, i32 2, i1 false, i1 false, i1 false, !9}
!9 = !{i32 0, i32 9}
!10 = !{i32 0, %struct.Path_0 undef, !11}
!11 = !{!12, !12}
!12 = !{i32 0, i32 13107}
!13 = !{null, !"", null, !3, !14}
!14 = !{i32 0, i64 8589934592}
!15 = !{void ()* @start, !"start", null, null, !16}
!16 = !{i32 8, i32 7}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWTexture2D<vector<float, 4> >" = type { <4 x float> }
%struct.Shadow_0 = type { i32 }
%dx.types.HitObject = type { i8* }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }

@image = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.dispatchRaysIndex.i32(i32, i8) #0

; Function Attrs: nounwind readnone
declare %dx.types.HitObject @dx.op.hitObject_MakeNop(i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.HitObject @dx.op.hitObject_MakeMiss(i32, i32, i32, float, float, float, float, float, float, float, float) #0

; Function Attrs: nounwind readnone
declare %dx.types.HitObject @dx.op.hitObject_SetShaderTableIndex(i32, %dx.types.HitObject, i32) #0

; Function Attrs: nounwind
declare void @dx.op.maybeReorderThread(i32, %dx.types.HitObject, i32, i32) #1

; Function Attrs: nounwind readnone
declare i1 @dx.op.hitObject_StateScalar.i1(i32, %dx.types.HitObject) #0

; Function Attrs: nounwind
declare void @dx.op.hitObject_Invoke.struct.Shadow_0(i32, %dx.types.HitObject, %struct.Shadow_0*) #1

; Function Attrs: nounwind readnone
declare float @dx.op.hitObject_StateScalar.f32(i32, %dx.types.HitObject) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.hitObject_StateScalar.i32(i32, %dx.types.HitObject) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #2

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare void @dx.op.textureStore.f32(i32, %dx.types.Handle, i32, i32, i32, float, float, float, float, i8) #1

define void @choose() {
  %1 = alloca %struct.Shadow_0, align 4
  %2 = alloca [2 x %dx.types.HitObject], align 4
  %3 = load %dx.types.Handle, %dx.types.Handle* @image, align 4
  %4 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %3)  ; CreateHandleForLib(Resource)
  %5 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %4, %dx.types.ResourceProperties { i32 4098, i32 1033 })  ; AnnotateHandle(res,props)
  %6 = call i32 @dx.op.dispatchRaysIndex.i32(i32 145, i8 0)  ; DispatchRaysIndex(col)
  %7 = call i32 @dx.op.dispatchRaysIndex.i32(i32 145, i8 1)  ; DispatchRaysIndex(col)
  %8 = getelementptr %struct.Shadow_0, %struct.Shadow_0* %1, i32 0, i32 0
  store i32 0, i32* %8, align 4
  %9 = call %dx.types.HitObject @dx.op.hitObject_MakeNop(i32 266)  ; HitObject_MakeNop()
  %10 = getelementptr [2 x %dx.types.HitObject], [2 x %dx.types.HitObject]* %2, i32 0, i32 0
  store %dx.types.HitObject %9, %dx.types.HitObject* %10, align 4
  %11 = getelementptr [2 x %dx.types.HitObject], [2 x %dx.types.HitObject]* %2, i32 0, i32 1
  store %dx.types.HitObject %9, %dx.types.HitObject* %11, align 4
  store %dx.types.HitObject %9, %dx.types.HitObject* %10, align 4
  %12 = uitofp i32 %6 to float
  %13 = uitofp i32 %7 to float
  %14 = call %dx.types.HitObject @dx.op.hitObject_MakeMiss(i32 265, i32 1, i32 2, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0x3F847AE140000000, float %12, float %13, float 2.000000e+00, float 1.000000e+02)  ; HitObject_MakeMiss(RayFlags,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax)
  store %dx.types.HitObject %14, %dx.types.HitObject* %11, align 4
  %15 = load %dx.types.HitObject, %dx.types.HitObject* %10, align 4
  %16 = call %dx.types.HitObject @dx.op.hitObject_SetShaderTableIndex(i32 287, %dx.types.HitObject %15, i32 %6)  ; HitObject_SetShaderTableIndex(hitObject,shaderTableIndex)
  store %dx.types.HitObject %16, %dx.types.HitObject* %10, align 4
  call void @dx.op.maybeReorderThread(i32 268, %dx.types.HitObject %9, i32 %6, i32 4)  ; MaybeReorderThread(hitObject,coherenceHint,numCoherenceHintBitsFromLSB)
  %17 = and i32 %6, 1
  %18 = getelementptr [2 x %dx.types.HitObject], [2 x %dx.types.HitObject]* %2, i32 0, i32 %17
  %19 = load %dx.types.HitObject, %dx.types.HitObject* %18, align 4
  %20 = call i1 @dx.op.hitObject_StateScalar.i1(i32 271, %dx.types.HitObject %19)  ; HitObject_IsNop(hitObject)
  br i1 %20, label %21, label %23

; <label>:21                                      ; preds = %0
  %22 = load %dx.types.HitObject, %dx.types.HitObject* %18, align 4
  call void @dx.op.maybeReorderThread(i32 268, %dx.types.HitObject %22, i32 undef, i32 0)  ; MaybeReorderThread(hitObject,coherenceHint,numCoherenceHintBitsFromLSB)
  br label %23

; <label>:23                                      ; preds = %21, %0
  %24 = load %dx.types.HitObject, %dx.types.HitObject* %11, align 4
  call void @dx.op.hitObject_Invoke.struct.Shadow_0(i32 267, %dx.types.HitObject %24, %struct.Shadow_0* %1)  ; HitObject_Invoke(hitObject,payload)
  %25 = load i32, i32* %8, align 4
  %26 = icmp ne i32 %25, 0
  br i1 %26, label %27, label %30

; <label>:27                                      ; preds = %23
  %28 = load %dx.types.HitObject, %dx.types.HitObject* %11, align 4
  %29 = call float @dx.op.hitObject_StateScalar.f32(i32 273, %dx.types.HitObject %28)  ; HitObject_RayTMin(hitObject)
  br label %34

; <label>:30                                      ; preds = %23
  %31 = load %dx.types.HitObject, %dx.types.HitObject* %10, align 4
  %32 = call i32 @dx.op.hitObject_StateScalar.i32(i32 286, %dx.types.HitObject %31)  ; HitObject_ShaderTableIndex(hitObject)
  %33 = uitofp i32 %32 to float
  br label %34

; <label>:34                                      ; preds = %30, %27
  %35 = phi float [ %29, %27 ], [ %33, %30 ]
  call void @dx.op.textureStore.f32(i32 67, %dx.types.Handle %5, i32 %6, i32 %7, i32 undef, float %35, float %35, float %35, float %35, i8 15)  ; TextureStore(srv,coord0,coord1,coord2,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { nounwind readonly }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.dxrPayloadAnnotations = !{!7}
!dx.entryPoints = !{!10, !12}

!0 = !{!"slag"}
!1 = !{i32 1, i32 9}
!2 = !{!"lib", i32 6, i32 9}
!3 = !{null, !4, null, null}
!4 = !{!5}
!5 = !{i32 0, %"class.RWTexture2D<vector<float, 4> >"* bitcast (%dx.types.Handle* @image to %"class.RWTexture2D<vector<float, 4> >"*), !"image", i32 0, i32 0, i32 1, i32 2, i1 false, i1 false, i1 false, !6}
!6 = !{i32 0, i32 9}
!7 = !{i32 0, %struct.Shadow_0 undef, !8}
!8 = !{!9}
!9 = !{i32 0, i32 13107}
!10 = !{null, !"", null, !3, !11}
!11 = !{i32 0, i64 8589934592}
!12 = !{void ()* @choose, !"choose", null, null, !13}
!13 = !{i32 8, i32 7}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%struct.Path_0 = type { <4 x float>, i32 }
%struct.BuiltInTriangleIntersectionAttributes_0 = type { <2 x float> }
%dx.types.HitObject = type { i8* }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }

@scene = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare float @dx.op.worldRayDirection.f32(i32, i8) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare %dx.types.HitObject @dx.op.hitObject_TraceRay.struct.Path_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Path_0*) #2

; Function Attrs: nounwind readnone
declare i1 @dx.op.hitObject_StateScalar.i1(i32, %dx.types.HitObject) #0

; Function Attrs: nounwind
declare void @dx.op.hitObject_Invoke.struct.Path_0(i32, %dx.types.HitObject, %struct.Path_0*) #2

define void @bounce(%struct.Path_0* %0, %struct.BuiltInTriangleIntersectionAttributes_0* %1) {
  %3 = alloca %dx.types.HitObject, align 4
  %4 = load %dx.types.Handle, %dx.types.Handle* @scene, align 4
  %5 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %4)  ; CreateHandleForLib(Resource)
  %6 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %5, %dx.types.ResourceProperties { i32 16, i32 0 })  ; AnnotateHandle(res,props)
  %7 = getelementptr %struct.Path_0, %struct.Path_0* %0, i32 0, i32 1
  %8 = load i32, i32* %7, align 4
  %9 = add i32 %8, 1
  store i32 %9, i32* %7, align 4
  %10 = icmp ugt i32 %8, 3
  br i1 %10, label %11, label %12

; <label>:11                                      ; preds = %2
  br label %23

; <label>:12                                      ; preds = %2
  %13 = call float @dx.op.worldRayDirection.f32(i32 148, i8 0)  ; WorldRayDirection(col)
  %14 = call float @dx.op.worldRayDirection.f32(i32 148, i8 1)  ; WorldRayDirection(col)
  %15 = call float @dx.op.worldRayDirection.f32(i32 148, i8 2)  ; WorldRayDirection(col)
  %16 = call %dx.types.HitObject @dx.op.hitObject_TraceRay.struct.Path_0(i32 262, %dx.types.Handle %6, i32 0, i32 255, i32 0, i32 1, i32 0, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0x3F847AE140000000, float %13, float %14, float %15, float 1.000000e+02, %struct.Path_0* %0)  ; HitObject_TraceRay(accelerationStructure,rayFlags,instanceInclusionMask,rayContributionToHitGroupIndex,multiplierForGeometryContributionToHitGroupIndex,missShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  store %dx.types.HitObject %16, %dx.types.HitObject* %3, align 4
  %17 = load %dx.types.HitObject, %dx.types.HitObject* %3, align 4
  %18 = call i1 @dx.op.hitObject_StateScalar.i1(i32 269, %dx.types.HitObject %17)  ; HitObject_IsMiss(hitObject)
  %19 = xor i1 %18, true
  br i1 %19, label %20, label %22

; <label>:20                                      ; preds = %12
  %21 = load %dx.types.HitObject, %dx.types.HitObject* %3, align 4
  call void @dx.op.hitObject_Invoke.struct.Path_0(i32 267, %dx.types.HitObject %21, %struct.Path_0* %0)  ; HitObject_Invoke(hitObject,payload)
  br label %22

; <label>:22                                      ; preds = %20, %12
  br label %23

; <label>:23                                      ; preds = %22, %11
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.dxrPayloadAnnotations = !{!7}
!dx.entryPoints = !{!10, !11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 9}
!2 = !{!"lib", i32 6, i32 9}
!3 = !{!4, null, null, null}
!4 = !{!5}
!5 = !{i32 0, %struct.RaytracingAccelerationStructure* bitcast (%dx.types.Handle* @scene to %struct.RaytracingAccelerationStructure*), !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !6}
!6 = !{i32 0, i32 4}
!7 = !{i32 0, %struct.Path_0 undef, !8}
!8 = !{!9, !9}
!9 = !{i32 0, i32 13107}
!10 = !{null, !"", null, !3, null}
!11 = !{void (%struct.Path_0*, %struct.BuiltInTriangleIntersectionAttributes_0*)* @bounce, !"bounce", null, null, !12}
!12 = !{i32 8, i32 10, i32 6, i32 20, i32 7, i32 8}
