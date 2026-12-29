target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%struct.RayPayload_t_0 = type { <4 x float> }
%dx.types.Handle = type { i8* }
%struct.RayPayload_t_1 = type { [3 x float] }
%struct.DummyRayPayload_0 = type { i32 }
%struct.Part_0 = type { i32, [6 x float] }
%struct.Said_0 = type { float, float }
%struct.ForceVarIntoStructTemporarily_t_0 = type { float }
%struct.DummyCallablePayload_0 = type { i32 }

@scene = external constant %struct.RaytracingAccelerationStructure, align 4
@results = external constant %"class.RWStructuredBuffer<vector<float, 4> >", align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32, %struct.RaytracingAccelerationStructure) #0

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.RayPayload_t_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.RayPayload_t_0*) #1

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.RayPayload_t_1(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.RayPayload_t_1*) #1

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.DummyRayPayload_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.DummyRayPayload_0*) #1

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Part_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Part_0*) #1

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Said_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Said_0*) #1

; Function Attrs: nounwind
declare void @dx.op.callShader.struct.ForceVarIntoStructTemporarily_t_0(i32, i32, %struct.ForceVarIntoStructTemporarily_t_0*) #1

; Function Attrs: nounwind
declare void @dx.op.callShader.struct.DummyCallablePayload_0(i32, i32, %struct.DummyCallablePayload_0*) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32, %"class.RWStructuredBuffer<vector<float, 4> >") #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @every() {
  %1 = alloca %struct.RayPayload_t_0, align 4
  %2 = load %struct.RaytracingAccelerationStructure, %struct.RaytracingAccelerationStructure* @scene, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32 160, %struct.RaytracingAccelerationStructure %2)  ; CreateHandleForLib(Resource)
  %4 = alloca %struct.RayPayload_t_1, align 4
  %5 = alloca %struct.DummyRayPayload_0, align 4
  %6 = alloca %struct.Part_0, align 4
  %7 = alloca %struct.Said_0, align 4
  %8 = alloca %struct.ForceVarIntoStructTemporarily_t_0, align 4
  %9 = alloca %struct.DummyCallablePayload_0, align 4
  %10 = load %"class.RWStructuredBuffer<vector<float, 4> >", %"class.RWStructuredBuffer<vector<float, 4> >"* @results, align 4
  %11 = call %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32 160, %"class.RWStructuredBuffer<vector<float, 4> >" %10)  ; CreateHandleForLib(Resource)
  %12 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %1, i32 0, i32 0, i32 0
  store float 1.000000e+00, float* %12, align 4
  %13 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %1, i32 0, i32 0, i32 1
  store float 1.000000e+00, float* %13, align 4
  %14 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %1, i32 0, i32 0, i32 2
  store float 1.000000e+00, float* %14, align 4
  %15 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %1, i32 0, i32 0, i32 3
  store float 1.000000e+00, float* %15, align 4
  call void @dx.op.traceRay.struct.RayPayload_t_0(i32 157, %dx.types.Handle %3, i32 0, i32 255, i32 0, i32 1, i32 0, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, %struct.RayPayload_t_0* %1)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %16 = load float, float* %12, align 4
  %17 = load float, float* %13, align 4
  %18 = load float, float* %14, align 4
  %19 = load float, float* %15, align 4
  %20 = getelementptr %struct.RayPayload_t_1, %struct.RayPayload_t_1* %4, i32 0, i32 0, i32 0
  store float 1.000000e+00, float* %20, align 4
  %21 = getelementptr %struct.RayPayload_t_1, %struct.RayPayload_t_1* %4, i32 0, i32 0, i32 1
  store float 2.000000e+00, float* %21, align 4
  %22 = getelementptr %struct.RayPayload_t_1, %struct.RayPayload_t_1* %4, i32 0, i32 0, i32 2
  store float 3.000000e+00, float* %22, align 4
  call void @dx.op.traceRay.struct.RayPayload_t_1(i32 157, %dx.types.Handle %3, i32 0, i32 255, i32 0, i32 1, i32 1, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, %struct.RayPayload_t_1* %4)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %23 = load float, float* %22, align 4
  call void @dx.op.traceRay.struct.DummyRayPayload_0(i32 157, %dx.types.Handle %3, i32 0, i32 255, i32 0, i32 1, i32 2, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, %struct.DummyRayPayload_0* %5)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %24 = getelementptr %struct.Part_0, %struct.Part_0* %6, i32 0, i32 0
  store i32 0, i32* %24, align 4
  %25 = getelementptr %struct.Part_0, %struct.Part_0* %6, i32 0, i32 1, i32 0
  store float 0.000000e+00, float* %25, align 4
  %26 = getelementptr %struct.Part_0, %struct.Part_0* %6, i32 0, i32 1, i32 1
  store float 0.000000e+00, float* %26, align 4
  %27 = getelementptr %struct.Part_0, %struct.Part_0* %6, i32 0, i32 1, i32 2
  store float 0.000000e+00, float* %27, align 4
  %28 = getelementptr %struct.Part_0, %struct.Part_0* %6, i32 0, i32 1, i32 3
  store float 0.000000e+00, float* %28, align 4
  %29 = getelementptr %struct.Part_0, %struct.Part_0* %6, i32 0, i32 1, i32 4
  store float 0.000000e+00, float* %29, align 4
  %30 = getelementptr %struct.Part_0, %struct.Part_0* %6, i32 0, i32 1, i32 5
  store float 0.000000e+00, float* %30, align 4
  call void @dx.op.traceRay.struct.Part_0(i32 157, %dx.types.Handle %3, i32 0, i32 255, i32 0, i32 1, i32 3, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, %struct.Part_0* %6)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %31 = load float, float* %28, align 4
  %32 = load float, float* %29, align 4
  %33 = load float, float* %30, align 4
  %34 = getelementptr %struct.Said_0, %struct.Said_0* %7, i32 0, i32 0
  store float 0.000000e+00, float* %34, align 4
  %35 = getelementptr %struct.Said_0, %struct.Said_0* %7, i32 0, i32 1
  store float 0.000000e+00, float* %35, align 4
  call void @dx.op.traceRay.struct.Said_0(i32 157, %dx.types.Handle %3, i32 0, i32 255, i32 0, i32 1, i32 4, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, float 1.000000e+00, %struct.Said_0* %7)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %36 = getelementptr %struct.ForceVarIntoStructTemporarily_t_0, %struct.ForceVarIntoStructTemporarily_t_0* %8, i32 0, i32 0
  store float %17, float* %36, align 4
  call void @dx.op.callShader.struct.ForceVarIntoStructTemporarily_t_0(i32 159, i32 0, %struct.ForceVarIntoStructTemporarily_t_0* %8)  ; CallShader(ShaderIndex,Parameter)
  %37 = load float, float* %36, align 4
  call void @dx.op.callShader.struct.DummyCallablePayload_0(i32 159, i32 1, %struct.DummyCallablePayload_0* %9)  ; CallShader(ShaderIndex,Parameter)
  %38 = fmul fast float %16, %23
  %39 = fmul fast float %37, %23
  %40 = fmul fast float %18, %23
  %41 = fmul fast float %19, %23
  %42 = load float, float* %34, align 4
  %43 = fmul fast float %31, %42
  %44 = fmul fast float %32, %42
  %45 = fmul fast float %33, %42
  %46 = fadd fast float %38, %43
  %47 = fadd fast float %39, %44
  %48 = fadd fast float %40, %45
  %49 = fadd fast float %41, %45
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %11, i32 0, i32 0, float %46, float %47, float %48, float %49, i8 15, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!11, !13}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{!5, !8, null, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* @scene, !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* @results, !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 16}
!11 = !{null, !"", null, !4, !12}
!12 = !{i32 0, i64 16}
!13 = !{void ()* @every, !"every", null, null, !14}
!14 = !{i32 8, i32 7}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RayPayload_t_0 = type { <4 x float> }

define void @number(%struct.RayPayload_t_0* %0) {
  %2 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %0, i32 0, i32 0, i32 3
  store float 2.000000e+00, float* %2, align 4
  ret void
}

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4, !5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !"", null, null, null}
!5 = !{void (%struct.RayPayload_t_0*)* @number, !"number", null, null, !6}
!6 = !{i32 8, i32 11, i32 6, i32 16}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RayPayload_t_0 = type { [3 x float] }

define void @numbers(%struct.RayPayload_t_0* %0) {
  %2 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %0, i32 0, i32 0, i32 0
  %3 = load float, float* %2, align 4
  %4 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %0, i32 0, i32 0, i32 1
  %5 = load float, float* %4, align 4
  %6 = fadd fast float %5, %3
  store float %6, float* %4, align 4
  ret void
}

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4, !5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !"", null, null, null}
!5 = !{void (%struct.RayPayload_t_0*)* @numbers, !"numbers", null, null, !6}
!6 = !{i32 8, i32 11, i32 6, i32 12}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%struct.DummyRayPayload_0 = type { i32 }
%dx.types.Handle = type { i8* }

@results = external constant %"class.RWStructuredBuffer<vector<float, 4> >", align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32, %"class.RWStructuredBuffer<vector<float, 4> >") #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @none(%struct.DummyRayPayload_0* %0) {
  %2 = load %"class.RWStructuredBuffer<vector<float, 4> >", %"class.RWStructuredBuffer<vector<float, 4> >"* @results, align 4
  %3 = call %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32 160, %"class.RWStructuredBuffer<vector<float, 4> >" %2)  ; CreateHandleForLib(Resource)
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 1, i32 0, float 3.000000e+00, float 3.000000e+00, float 3.000000e+00, float 3.000000e+00, i8 15, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8, !10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* @results, !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 16}
!8 = !{null, !"", null, !4, !9}
!9 = !{i32 0, i64 16}
!10 = !{void (%struct.DummyRayPayload_0*)* @none, !"none", null, null, !11}
!11 = !{i32 8, i32 11, i32 6, i32 4}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%struct.DummyRayPayload_0 = type { i32 }
%dx.types.Handle = type { i8* }

@results = external constant %"class.RWStructuredBuffer<vector<float, 4> >", align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32, %"class.RWStructuredBuffer<vector<float, 4> >") #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @without(%struct.DummyRayPayload_0* %0) {
  %2 = load %"class.RWStructuredBuffer<vector<float, 4> >", %"class.RWStructuredBuffer<vector<float, 4> >"* @results, align 4
  %3 = call %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32 160, %"class.RWStructuredBuffer<vector<float, 4> >" %2)  ; CreateHandleForLib(Resource)
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 1, i32 0, float 4.000000e+00, float 4.000000e+00, float 4.000000e+00, float 4.000000e+00, i8 15, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8, !10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* @results, !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 16}
!8 = !{null, !"", null, !4, !9}
!9 = !{i32 0, i64 16}
!10 = !{void (%struct.DummyRayPayload_0*)* @without, !"without", null, null, !11}
!11 = !{i32 8, i32 11, i32 6, i32 4}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Part_0 = type { i32, [6 x float] }
%struct.HitAttributes_t_0 = type { <2 x float> }

; Function Attrs: nounwind readnone
declare float @dx.op.worldRayOrigin.f32(i32, i8) #0

define void @part(%struct.Part_0* %0, %struct.HitAttributes_t_0* %1) {
  %3 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 0
  %4 = load i32, i32* %3, align 4
  %5 = icmp ne i32 %4, 0
  %6 = xor i1 %5, true
  %7 = zext i1 %6 to i32
  store i32 %7, i32* %3, align 4
  %8 = call float @dx.op.worldRayOrigin.f32(i32 147, i8 0)  ; WorldRayOrigin(col)
  %9 = call float @dx.op.worldRayOrigin.f32(i32 147, i8 1)  ; WorldRayOrigin(col)
  %10 = call float @dx.op.worldRayOrigin.f32(i32 147, i8 2)  ; WorldRayOrigin(col)
  %11 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 3
  store float %8, float* %11, align 4
  %12 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 4
  store float %9, float* %12, align 4
  %13 = getelementptr %struct.Part_0, %struct.Part_0* %0, i32 0, i32 1, i32 5
  store float %10, float* %13, align 4
  ret void
}

attributes #0 = { nounwind readnone }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4, !5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !"", null, null, null}
!5 = !{void (%struct.Part_0*, %struct.HitAttributes_t_0*)* @part, !"part", null, null, !6}
!6 = !{i32 8, i32 10, i32 6, i32 28, i32 7, i32 8}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%struct.DummyRayPayload_0 = type { i32 }
%struct.HitAttributes_t_0 = type { <2 x float> }
%dx.types.Handle = type { i8* }

@results = external constant %"class.RWStructuredBuffer<vector<float, 4> >", align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32, %"class.RWStructuredBuffer<vector<float, 4> >") #0

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #1

define void @place(%struct.DummyRayPayload_0* %0, %struct.HitAttributes_t_0* %1) {
  %3 = load %"class.RWStructuredBuffer<vector<float, 4> >", %"class.RWStructuredBuffer<vector<float, 4> >"* @results, align 4
  %4 = call %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32 160, %"class.RWStructuredBuffer<vector<float, 4> >" %3)  ; CreateHandleForLib(Resource)
  %5 = getelementptr %struct.HitAttributes_t_0, %struct.HitAttributes_t_0* %1, i32 0, i32 0, i32 0
  %6 = load float, float* %5, align 4
  %7 = getelementptr %struct.HitAttributes_t_0, %struct.HitAttributes_t_0* %1, i32 0, i32 0, i32 1
  %8 = load float, float* %7, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %4, i32 1, i32 0, float %6, float %8, float %6, float %8, i8 15, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8, !10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* @results, !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 16}
!8 = !{null, !"", null, !4, !9}
!9 = !{i32 0, i64 16}
!10 = !{void (%struct.DummyRayPayload_0*, %struct.HitAttributes_t_0*)* @place, !"place", null, null, !11}
!11 = !{i32 8, i32 10, i32 6, i32 4, i32 7, i32 8}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Said_0 = type { float, float }
%struct.RayPayload_t_0 = type { %struct.Said_0, i32 }
%struct.HitAttributes_t_0 = type { [2 x float] }

define void @both(%struct.RayPayload_t_0* %0, %struct.HitAttributes_t_0* %1) {
  %3 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %0, i32 0, i32 1
  store i32 3, i32* %3, align 4
  %4 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %0, i32 0, i32 0, i32 1
  %5 = load float, float* %4, align 4
  %6 = getelementptr %struct.HitAttributes_t_0, %struct.HitAttributes_t_0* %1, i32 0, i32 0, i32 1
  %7 = load float, float* %6, align 4
  %8 = fmul fast float %5, %7
  %9 = getelementptr %struct.RayPayload_t_0, %struct.RayPayload_t_0* %0, i32 0, i32 0, i32 0
  store float %8, float* %9, align 4
  ret void
}

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4, !5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !"", null, null, null}
!5 = !{void (%struct.RayPayload_t_0*, %struct.HitAttributes_t_0*)* @both, !"both", null, null, !6}
!6 = !{i32 8, i32 9, i32 6, i32 12, i32 7, i32 8}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.ForceVarIntoStructTemporarily_t_0 = type { float }

define void @change(%struct.ForceVarIntoStructTemporarily_t_0* %0) {
  %2 = getelementptr %struct.ForceVarIntoStructTemporarily_t_0, %struct.ForceVarIntoStructTemporarily_t_0* %0, i32 0, i32 0
  %3 = load float, float* %2, align 4
  %4 = fmul fast float %3, 2.000000e+00
  store float %4, float* %2, align 4
  ret void
}

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4, !5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !"", null, null, null}
!5 = !{void (%struct.ForceVarIntoStructTemporarily_t_0*)* @change, !"change", null, null, !6}
!6 = !{i32 8, i32 12, i32 6, i32 4}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.DummyHitAttributes_0 = type { i32 }

; Function Attrs: nounwind
declare i1 @dx.op.reportHit.struct.DummyHitAttributes_0(i32, float, i32, %struct.DummyHitAttributes_0*) #0

define void @empty() {
  %1 = alloca %struct.DummyHitAttributes_0, align 4
  %2 = alloca %struct.DummyHitAttributes_0, align 4
  %3 = getelementptr %struct.DummyHitAttributes_0, %struct.DummyHitAttributes_0* %1, i32 0, i32 0
  store i32 0, i32* %3, align 4
  %4 = call i1 @dx.op.reportHit.struct.DummyHitAttributes_0(i32 158, float 1.000000e+00, i32 0, %struct.DummyHitAttributes_0* %1)  ; ReportHit(THit,HitKind,Attributes)
  %5 = getelementptr %struct.DummyHitAttributes_0, %struct.DummyHitAttributes_0* %2, i32 0, i32 0
  store i32 0, i32* %5, align 4
  %6 = call i1 @dx.op.reportHit.struct.DummyHitAttributes_0(i32 158, float 2.000000e+00, i32 0, %struct.DummyHitAttributes_0* %2)  ; ReportHit(THit,HitKind,Attributes)
  ret void
}

attributes #0 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4, !5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !"", null, null, null}
!5 = !{void ()* @empty, !"empty", null, null, !6}
!6 = !{i32 8, i32 8}
