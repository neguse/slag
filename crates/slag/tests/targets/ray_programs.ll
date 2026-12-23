target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%"class.RWStructuredBuffer<vector<float, 4> >" = type { <4 x float> }
%struct.Color_0 = type { <4 x float> }
%dx.types.Handle = type { i8* }
%struct.Lamp_0 = type { <3 x float>, float }

@scene = external constant %struct.RaytracingAccelerationStructure, align 4
@image = external constant %"class.RWStructuredBuffer<vector<float, 4> >", align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.dispatchRaysIndex.i32(i32, i8) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32, %struct.RaytracingAccelerationStructure) #1

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Color_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Color_0*) #2

; Function Attrs: nounwind
declare void @dx.op.callShader.struct.Lamp_0(i32, i32, %struct.Lamp_0*) #2

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32, %"class.RWStructuredBuffer<vector<float, 4> >") #1

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

define void @start() {
  %1 = alloca %struct.Color_0, align 4
  %2 = load %struct.RaytracingAccelerationStructure, %struct.RaytracingAccelerationStructure* @scene, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32 160, %struct.RaytracingAccelerationStructure %2)  ; CreateHandleForLib(Resource)
  %4 = alloca %struct.Lamp_0, align 4
  %5 = load %"class.RWStructuredBuffer<vector<float, 4> >", %"class.RWStructuredBuffer<vector<float, 4> >"* @image, align 4
  %6 = call %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<vector<float, 4> >"(i32 160, %"class.RWStructuredBuffer<vector<float, 4> >" %5)  ; CreateHandleForLib(Resource)
  %7 = call i32 @dx.op.dispatchRaysIndex.i32(i32 145, i8 0)  ; DispatchRaysIndex(col)
  %8 = uitofp i32 %7 to float
  %9 = getelementptr %struct.Color_0, %struct.Color_0* %1, i32 0, i32 0, i32 0
  store float 0.000000e+00, float* %9, align 4
  %10 = getelementptr %struct.Color_0, %struct.Color_0* %1, i32 0, i32 0, i32 1
  store float 0.000000e+00, float* %10, align 4
  %11 = getelementptr %struct.Color_0, %struct.Color_0* %1, i32 0, i32 0, i32 2
  store float 0.000000e+00, float* %11, align 4
  %12 = getelementptr %struct.Color_0, %struct.Color_0* %1, i32 0, i32 0, i32 3
  store float 0.000000e+00, float* %12, align 4
  call void @dx.op.traceRay.struct.Color_0(i32 157, %dx.types.Handle %3, i32 1, i32 255, i32 0, i32 0, i32 0, float %8, float 0.000000e+00, float -1.000000e+00, float 0x3F847AE140000000, float 0.000000e+00, float 0.000000e+00, float 1.000000e+00, float 1.000000e+02, %struct.Color_0* %1)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %13 = load float, float* %9, align 4
  %14 = load float, float* %10, align 4
  %15 = load float, float* %11, align 4
  %16 = getelementptr %struct.Lamp_0, %struct.Lamp_0* %4, i32 0, i32 0, i32 0
  store float %13, float* %16, align 4
  %17 = getelementptr %struct.Lamp_0, %struct.Lamp_0* %4, i32 0, i32 0, i32 1
  store float %14, float* %17, align 4
  %18 = getelementptr %struct.Lamp_0, %struct.Lamp_0* %4, i32 0, i32 0, i32 2
  store float %15, float* %18, align 4
  %19 = getelementptr %struct.Lamp_0, %struct.Lamp_0* %4, i32 0, i32 1
  store float 1.000000e+00, float* %19, align 4
  call void @dx.op.callShader.struct.Lamp_0(i32 159, i32 2, %struct.Lamp_0* %4)  ; CallShader(ShaderIndex,Parameter)
  %20 = load float, float* %9, align 4
  %21 = load float, float* %10, align 4
  %22 = load float, float* %11, align 4
  %23 = load float, float* %12, align 4
  %24 = load float, float* %19, align 4
  %25 = fmul fast float %20, %24
  %26 = fmul fast float %21, %24
  %27 = fmul fast float %22, %24
  %28 = fmul fast float %23, %24
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %6, i32 %7, i32 0, float %25, float %26, float %27, float %28, i8 15, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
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
!9 = !{i32 0, %"class.RWStructuredBuffer<vector<float, 4> >"* @image, !"image", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 16}
!11 = !{null, !"", null, !4, !12}
!12 = !{i32 0, i64 16}
!13 = !{void ()* @start, !"start", null, null, !14}
!14 = !{i32 8, i32 7}
