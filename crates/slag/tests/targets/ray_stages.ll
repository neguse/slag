target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%"class.RWTexture2D<vector<float, 4> >" = type { <4 x float> }
%entryPointParams = type { [3 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.f32 = type { float, float, float, float }
%struct.Payload_0 = type { <4 x float>, i32 }

@entryPointParams = external constant %entryPointParams, align 4
@scene = external constant %struct.RaytracingAccelerationStructure, align 4
@image = external constant %"class.RWTexture2D<vector<float, 4> >", align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.entryPointParams(i32, %entryPointParams) #0

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.dispatchRaysIndex.i32(i32, i8) #1

; Function Attrs: nounwind readnone
declare i32 @dx.op.dispatchRaysDimensions.i32(i32, i8) #1

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #1

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32, %struct.RaytracingAccelerationStructure) #0

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Payload_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Payload_0*) #2

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.RWTexture2D<vector<float, 4> >"(i32, %"class.RWTexture2D<vector<float, 4> >") #0

; Function Attrs: nounwind
declare void @dx.op.textureStore.f32(i32, %dx.types.Handle, i32, i32, i32, float, float, float, float, i8) #2

define void @start() {
  %1 = load %entryPointParams, %entryPointParams* @entryPointParams, align 4
  %2 = call %dx.types.Handle @dx.op.createHandleForLib.entryPointParams(i32 160, %entryPointParams %1)  ; CreateHandleForLib(Resource)
  %3 = alloca %struct.Payload_0, align 4
  %4 = load %struct.RaytracingAccelerationStructure, %struct.RaytracingAccelerationStructure* @scene, align 4
  %5 = call %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32 160, %struct.RaytracingAccelerationStructure %4)  ; CreateHandleForLib(Resource)
  %6 = load %"class.RWTexture2D<vector<float, 4> >", %"class.RWTexture2D<vector<float, 4> >"* @image, align 4
  %7 = call %dx.types.Handle @"dx.op.createHandleForLib.class.RWTexture2D<vector<float, 4> >"(i32 160, %"class.RWTexture2D<vector<float, 4> >" %6)  ; CreateHandleForLib(Resource)
  %8 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %2, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %9 = extractvalue %dx.types.CBufRet.f32 %8, 0
  %10 = extractvalue %dx.types.CBufRet.f32 %8, 1
  %11 = extractvalue %dx.types.CBufRet.f32 %8, 2
  %12 = call i32 @dx.op.dispatchRaysIndex.i32(i32 145, i8 0)  ; DispatchRaysIndex(col)
  %13 = call i32 @dx.op.dispatchRaysIndex.i32(i32 145, i8 1)  ; DispatchRaysIndex(col)
  %14 = uitofp i32 %12 to float
  %15 = uitofp i32 %13 to float
  %16 = call i32 @dx.op.dispatchRaysDimensions.i32(i32 146, i8 0)  ; DispatchRaysDimensions(col)
  %17 = call i32 @dx.op.dispatchRaysDimensions.i32(i32 146, i8 1)  ; DispatchRaysDimensions(col)
  %18 = uitofp i32 %16 to float
  %19 = uitofp i32 %17 to float
  %20 = fdiv fast float %14, %18
  %21 = fdiv fast float %15, %19
  %22 = fsub fast float %20, %9
  %23 = fsub fast float %21, %10
  %24 = fsub fast float 1.000000e+00, %11
  %25 = call float @dx.op.dot3.f32(i32 55, float %22, float %23, float %24, float %22, float %23, float %24)  ; Dot3(ax,ay,az,bx,by,bz)
  %26 = call float @dx.op.unary.f32(i32 25, float %25)  ; Rsqrt(value)
  %27 = fmul fast float %22, %26
  %28 = fmul fast float %23, %26
  %29 = fmul fast float %24, %26
  %30 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 0
  store float 0.000000e+00, float* %30, align 4
  %31 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 1
  store float 0.000000e+00, float* %31, align 4
  %32 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 2
  store float 0.000000e+00, float* %32, align 4
  %33 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 3
  store float 0.000000e+00, float* %33, align 4
  %34 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1
  store i32 0, i32* %34, align 4
  call void @dx.op.traceRay.struct.Payload_0(i32 157, %dx.types.Handle %5, i32 16, i32 255, i32 0, i32 1, i32 0, float %9, float %10, float %11, float 0x3F847AE140000000, float %27, float %28, float %29, float 1.000000e+03, %struct.Payload_0* %3)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %35 = load float, float* %30, align 4
  %36 = load float, float* %31, align 4
  %37 = load float, float* %32, align 4
  %38 = load float, float* %33, align 4
  call void @dx.op.textureStore.f32(i32 67, %dx.types.Handle %7, i32 %12, i32 %13, i32 undef, float %35, float %36, float %37, float %38, i8 15)  ; TextureStore(srv,coord0,coord1,coord2,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!13, !14}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{!5, !8, !11, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* @scene, !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %"class.RWTexture2D<vector<float, 4> >"* @image, !"image", i32 0, i32 0, i32 1, i32 2, i1 false, i1 false, i1 false, !10}
!10 = !{i32 0, i32 9}
!11 = !{!12}
!12 = !{i32 0, %entryPointParams* @entryPointParams, !"entryPointParams", i32 0, i32 1, i32 1, i32 12, null}
!13 = !{null, !"", null, !4, null}
!14 = !{void ()* @start, !"start", null, null, !15}
!15 = !{i32 8, i32 7}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Payload_0 = type { <4 x float>, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.worldRayDirection.f32(i32, i8) #0

; Function Attrs: nounwind readnone
declare float @dx.op.rayTMin.f32(i32) #0

define void @sky(%struct.Payload_0* %0) {
  %2 = call float @dx.op.worldRayDirection.f32(i32 148, i8 0)  ; WorldRayDirection(col)
  %3 = call float @dx.op.worldRayDirection.f32(i32 148, i8 1)  ; WorldRayDirection(col)
  %4 = call float @dx.op.worldRayDirection.f32(i32 148, i8 2)  ; WorldRayDirection(col)
  %5 = call float @dx.op.rayTMin.f32(i32 153)  ; RayTMin()
  %6 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 0
  store float %2, float* %6, align 4
  %7 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 1
  store float %3, float* %7, align 4
  %8 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 2
  store float %4, float* %8, align 4
  %9 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 3
  store float %5, float* %9, align 4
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
!5 = !{void (%struct.Payload_0*)* @sky, !"sky", null, null, !6}
!6 = !{i32 8, i32 11, i32 6, i32 20}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RaytracingAccelerationStructure = type { i32 }
%struct.Payload_0 = type { <4 x float>, i32 }
%struct.Hit_0 = type { <3 x float> }
%struct.Light_0 = type { <3 x float>, <3 x float> }
%dx.types.Handle = type { i8* }

@scene = external constant %struct.RaytracingAccelerationStructure, align 4

; Function Attrs: nounwind readnone
declare float @dx.op.worldRayOrigin.f32(i32, i8) #0

; Function Attrs: nounwind readnone
declare float @dx.op.worldRayDirection.f32(i32, i8) #0

; Function Attrs: nounwind readonly
declare float @dx.op.rayTCurrent.f32(i32) #1

; Function Attrs: nounwind readnone
declare float @dx.op.objectToWorld.f32(i32, i32, i8) #0

; Function Attrs: nounwind readnone
declare float @dx.op.tertiary.f32(i32, float, float, float) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.instanceID.i32(i32) #0

; Function Attrs: nounwind
declare void @dx.op.callShader.struct.Light_0(i32, i32, %struct.Light_0*) #2

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #0

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32, %struct.RaytracingAccelerationStructure) #1

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Payload_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Payload_0*) #2

define void @shade(%struct.Payload_0* %0, %struct.Hit_0* %1) {
  %3 = alloca [9 x float], align 4
  %4 = alloca %struct.Light_0, align 4
  %5 = alloca %struct.Payload_0, align 4
  %6 = load %struct.RaytracingAccelerationStructure, %struct.RaytracingAccelerationStructure* @scene, align 4
  %7 = call %dx.types.Handle @dx.op.createHandleForLib.struct.RaytracingAccelerationStructure(i32 160, %struct.RaytracingAccelerationStructure %6)  ; CreateHandleForLib(Resource)
  %8 = call float @dx.op.worldRayOrigin.f32(i32 147, i8 0)  ; WorldRayOrigin(col)
  %9 = call float @dx.op.worldRayOrigin.f32(i32 147, i8 1)  ; WorldRayOrigin(col)
  %10 = call float @dx.op.worldRayOrigin.f32(i32 147, i8 2)  ; WorldRayOrigin(col)
  %11 = call float @dx.op.worldRayDirection.f32(i32 148, i8 0)  ; WorldRayDirection(col)
  %12 = call float @dx.op.worldRayDirection.f32(i32 148, i8 1)  ; WorldRayDirection(col)
  %13 = call float @dx.op.worldRayDirection.f32(i32 148, i8 2)  ; WorldRayDirection(col)
  %14 = call float @dx.op.rayTCurrent.f32(i32 154)  ; RayTCurrent()
  %15 = fmul fast float %11, %14
  %16 = fmul fast float %12, %14
  %17 = fmul fast float %13, %14
  %18 = fadd fast float %8, %15
  %19 = fadd fast float %9, %16
  %20 = fadd fast float %10, %17
  %21 = call float @dx.op.objectToWorld.f32(i32 151, i32 0, i8 0)  ; ObjectToWorld(row,col)
  %22 = call float @dx.op.objectToWorld.f32(i32 151, i32 1, i8 0)  ; ObjectToWorld(row,col)
  %23 = call float @dx.op.objectToWorld.f32(i32 151, i32 2, i8 0)  ; ObjectToWorld(row,col)
  %24 = call float @dx.op.objectToWorld.f32(i32 151, i32 0, i8 1)  ; ObjectToWorld(row,col)
  %25 = call float @dx.op.objectToWorld.f32(i32 151, i32 1, i8 1)  ; ObjectToWorld(row,col)
  %26 = call float @dx.op.objectToWorld.f32(i32 151, i32 2, i8 1)  ; ObjectToWorld(row,col)
  %27 = call float @dx.op.objectToWorld.f32(i32 151, i32 0, i8 2)  ; ObjectToWorld(row,col)
  %28 = call float @dx.op.objectToWorld.f32(i32 151, i32 1, i8 2)  ; ObjectToWorld(row,col)
  %29 = call float @dx.op.objectToWorld.f32(i32 151, i32 2, i8 2)  ; ObjectToWorld(row,col)
  %30 = call float @dx.op.objectToWorld.f32(i32 151, i32 0, i8 3)  ; ObjectToWorld(row,col)
  %31 = call float @dx.op.objectToWorld.f32(i32 151, i32 1, i8 3)  ; ObjectToWorld(row,col)
  %32 = call float @dx.op.objectToWorld.f32(i32 151, i32 2, i8 3)  ; ObjectToWorld(row,col)
  br label %33

; <label>:33                                      ; preds = %105, %2
  %34 = phi i32 [ 0, %2 ], [ %106, %105 ]
  %35 = icmp slt i32 %34, 3
  br i1 %35, label %101, label %36

; <label>:36                                      ; preds = %33
  %37 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 0
  %38 = load float, float* %37, align 4
  %39 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 1
  %40 = load float, float* %39, align 4
  %41 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 2
  %42 = load float, float* %41, align 4
  %43 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 3
  %44 = load float, float* %43, align 4
  %45 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 4
  %46 = load float, float* %45, align 4
  %47 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 5
  %48 = load float, float* %47, align 4
  %49 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 6
  %50 = load float, float* %49, align 4
  %51 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 7
  %52 = load float, float* %51, align 4
  %53 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 8
  %54 = load float, float* %53, align 4
  %55 = getelementptr %struct.Hit_0, %struct.Hit_0* %1, i32 0, i32 0, i32 0
  %56 = load float, float* %55, align 4
  %57 = getelementptr %struct.Hit_0, %struct.Hit_0* %1, i32 0, i32 0, i32 1
  %58 = load float, float* %57, align 4
  %59 = getelementptr %struct.Hit_0, %struct.Hit_0* %1, i32 0, i32 0, i32 2
  %60 = load float, float* %59, align 4
  %61 = fmul fast float %38, %56
  %62 = call float @dx.op.tertiary.f32(i32 46, float %40, float %58, float %61)  ; FMad(a,b,c)
  %63 = call float @dx.op.tertiary.f32(i32 46, float %42, float %60, float %62)  ; FMad(a,b,c)
  %64 = fmul fast float %44, %56
  %65 = call float @dx.op.tertiary.f32(i32 46, float %46, float %58, float %64)  ; FMad(a,b,c)
  %66 = call float @dx.op.tertiary.f32(i32 46, float %48, float %60, float %65)  ; FMad(a,b,c)
  %67 = fmul fast float %50, %56
  %68 = call float @dx.op.tertiary.f32(i32 46, float %52, float %58, float %67)  ; FMad(a,b,c)
  %69 = call float @dx.op.tertiary.f32(i32 46, float %54, float %60, float %68)  ; FMad(a,b,c)
  %70 = getelementptr %struct.Light_0, %struct.Light_0* %4, i32 0, i32 0, i32 0
  store float %18, float* %70, align 4
  %71 = getelementptr %struct.Light_0, %struct.Light_0* %4, i32 0, i32 0, i32 1
  store float %19, float* %71, align 4
  %72 = getelementptr %struct.Light_0, %struct.Light_0* %4, i32 0, i32 0, i32 2
  store float %20, float* %72, align 4
  %73 = getelementptr %struct.Light_0, %struct.Light_0* %4, i32 0, i32 1, i32 0
  store float 0.000000e+00, float* %73, align 4
  %74 = getelementptr %struct.Light_0, %struct.Light_0* %4, i32 0, i32 1, i32 1
  store float 0.000000e+00, float* %74, align 4
  %75 = getelementptr %struct.Light_0, %struct.Light_0* %4, i32 0, i32 1, i32 2
  store float 0.000000e+00, float* %75, align 4
  %76 = call i32 @dx.op.instanceID.i32(i32 141)  ; InstanceID()
  call void @dx.op.callShader.struct.Light_0(i32 159, i32 %76, %struct.Light_0* %4)  ; CallShader(ShaderIndex,Parameter)
  %77 = load float, float* %73, align 4
  %78 = load float, float* %74, align 4
  %79 = load float, float* %75, align 4
  %80 = load float, float* %70, align 4
  %81 = load float, float* %71, align 4
  %82 = load float, float* %72, align 4
  %83 = fsub fast float %80, %18
  %84 = fsub fast float %81, %19
  %85 = fsub fast float %82, %20
  %86 = call float @dx.op.dot3.f32(i32 55, float %83, float %84, float %85, float %83, float %84, float %85)  ; Dot3(ax,ay,az,bx,by,bz)
  %87 = call float @dx.op.unary.f32(i32 25, float %86)  ; Rsqrt(value)
  %88 = fmul fast float %83, %87
  %89 = fmul fast float %84, %87
  %90 = fmul fast float %85, %87
  %91 = call float @dx.op.dot3.f32(i32 55, float %63, float %66, float %69, float %88, float %89, float %90)  ; Dot3(ax,ay,az,bx,by,bz)
  %92 = fmul fast float %77, %91
  %93 = fmul fast float %78, %91
  %94 = fmul fast float %79, %91
  %95 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 0
  store float %92, float* %95, align 4
  %96 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 1
  store float %93, float* %96, align 4
  %97 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 2
  store float %94, float* %97, align 4
  %98 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1
  %99 = load i32, i32* %98, align 4
  %100 = icmp ult i32 %99, 3
  br i1 %100, label %128, label %165

; <label>:101                                     ; preds = %33
  br label %102

; <label>:102                                     ; preds = %107, %101
  %103 = phi i32 [ 0, %101 ], [ %127, %107 ]
  %104 = icmp slt i32 %103, 3
  br i1 %104, label %107, label %105

; <label>:105                                     ; preds = %102
  %106 = add i32 %34, 1
  br label %33, !llvm.loop !11

; <label>:107                                     ; preds = %102
  %108 = icmp eq i32 %34, 1
  %109 = select i1 %108, float %22, float %23
  %110 = select i1 %108, float %25, float %26
  %111 = select i1 %108, float %28, float %29
  %112 = select i1 %108, float %31, float %32
  %113 = icmp eq i32 %34, 0
  %114 = select i1 %113, float %21, float %109
  %115 = select i1 %113, float %24, float %110
  %116 = select i1 %113, float %27, float %111
  %117 = select i1 %113, float %30, float %112
  %118 = icmp eq i32 %103, 2
  %119 = select i1 %118, float %116, float %117
  %120 = icmp eq i32 %103, 1
  %121 = select i1 %120, float %115, float %119
  %122 = icmp eq i32 %103, 0
  %123 = select i1 %122, float %114, float %121
  %124 = mul i32 %34, 3
  %125 = add i32 %124, %103
  %126 = getelementptr [9 x float], [9 x float]* %3, i32 0, i32 %125
  store float %123, float* %126, align 4
  %127 = add i32 %103, 1
  br label %102, !llvm.loop !13

; <label>:128                                     ; preds = %36
  %129 = load float, float* %95, align 4
  %130 = load float, float* %96, align 4
  %131 = load float, float* %97, align 4
  %132 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 3
  %133 = load float, float* %132, align 4
  %134 = call float @dx.op.dot3.f32(i32 55, float %63, float %66, float %69, float %11, float %12, float %13)  ; Dot3(ax,ay,az,bx,by,bz)
  %135 = fadd fast float %134, %134
  %136 = fmul fast float %135, %63
  %137 = fsub fast float %11, %136
  %138 = fmul fast float %135, %66
  %139 = fsub fast float %12, %138
  %140 = fmul fast float %135, %69
  %141 = fsub fast float %13, %140
  %142 = load i32, i32* %98, align 4
  %143 = add i32 %142, 1
  %144 = fsub fast float %137, %18
  %145 = fsub fast float %139, %19
  %146 = fsub fast float %141, %20
  %147 = call float @dx.op.dot3.f32(i32 55, float %144, float %145, float %146, float %144, float %145, float %146)  ; Dot3(ax,ay,az,bx,by,bz)
  %148 = call float @dx.op.unary.f32(i32 25, float %147)  ; Rsqrt(value)
  %149 = fmul fast float %144, %148
  %150 = fmul fast float %145, %148
  %151 = fmul fast float %146, %148
  %152 = getelementptr %struct.Payload_0, %struct.Payload_0* %5, i32 0, i32 0, i32 0
  store float 0.000000e+00, float* %152, align 4
  %153 = getelementptr %struct.Payload_0, %struct.Payload_0* %5, i32 0, i32 0, i32 1
  store float 0.000000e+00, float* %153, align 4
  %154 = getelementptr %struct.Payload_0, %struct.Payload_0* %5, i32 0, i32 0, i32 2
  store float 0.000000e+00, float* %154, align 4
  %155 = getelementptr %struct.Payload_0, %struct.Payload_0* %5, i32 0, i32 0, i32 3
  store float 0.000000e+00, float* %155, align 4
  %156 = getelementptr %struct.Payload_0, %struct.Payload_0* %5, i32 0, i32 1
  store i32 %143, i32* %156, align 4
  call void @dx.op.traceRay.struct.Payload_0(i32 157, %dx.types.Handle %7, i32 16, i32 255, i32 0, i32 1, i32 0, float %18, float %19, float %20, float 0x3F847AE140000000, float %149, float %150, float %151, float 1.000000e+03, %struct.Payload_0* %5)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %157 = load float, float* %152, align 4
  %158 = load float, float* %153, align 4
  %159 = load float, float* %154, align 4
  %160 = load float, float* %155, align 4
  %161 = fadd fast float %129, %157
  %162 = fadd fast float %130, %158
  %163 = fadd fast float %131, %159
  %164 = fadd fast float %133, %160
  store float %161, float* %95, align 4
  store float %162, float* %96, align 4
  store float %163, float* %97, align 4
  store float %164, float* %132, align 4
  br label %165

; <label>:165                                     ; preds = %128, %36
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
!dx.entryPoints = !{!8, !9}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{!5, null, null, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* @scene, !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{null, !"", null, !4, null}
!9 = !{void (%struct.Payload_0*, %struct.Hit_0*)* @shade, !"shade", null, null, !10}
!10 = !{i32 8, i32 10, i32 6, i32 20, i32 7, i32 12}
!11 = distinct !{!11, !12}
!12 = !{!"llvm.loop.unroll.full"}
!13 = distinct !{!13, !12}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Payload_0 = type { <4 x float>, i32 }
%struct.BuiltInTriangleIntersectionAttributes_0 = type { <2 x float> }

; Function Attrs: noreturn nounwind
declare void @dx.op.ignoreHit(i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.hitKind.i32(i32) #1

; Function Attrs: nounwind readnone
declare i32 @dx.op.rayFlags.i32(i32) #1

; Function Attrs: noreturn nounwind
declare void @dx.op.acceptHitAndEndSearch(i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.instanceIndex.i32(i32) #1

; Function Attrs: nounwind readnone
declare i32 @dx.op.geometryIndex.i32(i32) #1

define void @filter(%struct.Payload_0* %0, %struct.BuiltInTriangleIntersectionAttributes_0* %1) {
  %3 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 1
  %4 = load i32, i32* %3, align 4
  %5 = add i32 %4, 1
  store i32 %5, i32* %3, align 4
  %6 = getelementptr %struct.BuiltInTriangleIntersectionAttributes_0, %struct.BuiltInTriangleIntersectionAttributes_0* %1, i32 0, i32 0, i32 0
  %7 = load float, float* %6, align 4
  %8 = fcmp olt float %7, 0x3FB99999A0000000
  br i1 %8, label %9, label %10

; <label>:9                                       ; preds = %2
  call void @dx.op.ignoreHit(i32 155)  ; IgnoreHit()
  unreachable

; <label>:10                                      ; preds = %2
  %11 = call i32 @dx.op.hitKind.i32(i32 143)  ; HitKind()
  %12 = icmp eq i32 %11, 255
  br i1 %12, label %17, label %13

; <label>:13                                      ; preds = %10
  %14 = call i32 @dx.op.rayFlags.i32(i32 144)  ; RayFlags()
  %15 = and i32 %14, 1
  %16 = icmp ne i32 %15, 0
  br label %17

; <label>:17                                      ; preds = %13, %10
  %18 = phi i1 [ true, %10 ], [ %16, %13 ]
  br i1 %18, label %19, label %20

; <label>:19                                      ; preds = %17
  call void @dx.op.acceptHitAndEndSearch(i32 156)  ; AcceptHitAndEndSearch()
  unreachable

; <label>:20                                      ; preds = %17
  %21 = call i32 @dx.op.instanceIndex.i32(i32 142)  ; InstanceIndex()
  %22 = call i32 @dx.op.geometryIndex.i32(i32 213)  ; GeometryIndex()
  %23 = add i32 %21, %22
  %24 = uitofp i32 %23 to float
  %25 = getelementptr %struct.Payload_0, %struct.Payload_0* %0, i32 0, i32 0, i32 3
  store float %24, float* %25, align 4
  ret void
}

attributes #0 = { noreturn nounwind }
attributes #1 = { nounwind readnone }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4, !6}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 5}
!4 = !{null, !"", null, null, !5}
!5 = !{i32 0, i64 33554432}
!6 = !{void (%struct.Payload_0*, %struct.BuiltInTriangleIntersectionAttributes_0*)* @filter, !"filter", null, null, !7}
!7 = !{i32 8, i32 9, i32 6, i32 20, i32 7, i32 8}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Sphere = type { [4 x i32] }
%"class.StructuredBuffer<Sphere>" = type { %struct.Sphere }
%record = type { [4 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.CBufRet.f32 = type { float, float, float, float }
%struct.Hit_0 = type { <3 x float> }

@spheres = external constant %"class.StructuredBuffer<Sphere>", align 4
@record = external constant %record, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.primitiveIndex.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.StructuredBuffer<Sphere>"(i32, %"class.StructuredBuffer<Sphere>") #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind readnone
declare float @dx.op.objectRayOrigin.f32(i32, i8) #0

; Function Attrs: nounwind readnone
declare float @dx.op.objectRayDirection.f32(i32, i8) #0

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.record(i32, %record) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

; Function Attrs: nounwind
declare i1 @dx.op.reportHit.struct.Hit_0(i32, float, i32, %struct.Hit_0*) #2

; Function Attrs: nounwind readonly
declare float @dx.op.rayTCurrent.f32(i32) #1

define void @intersect() {
  %1 = load %"class.StructuredBuffer<Sphere>", %"class.StructuredBuffer<Sphere>"* @spheres, align 4
  %2 = call %dx.types.Handle @"dx.op.createHandleForLib.class.StructuredBuffer<Sphere>"(i32 160, %"class.StructuredBuffer<Sphere>" %1)  ; CreateHandleForLib(Resource)
  %3 = load %record, %record* @record, align 4
  %4 = call %dx.types.Handle @dx.op.createHandleForLib.record(i32 160, %record %3)  ; CreateHandleForLib(Resource)
  %5 = alloca %struct.Hit_0, align 4
  %6 = alloca %struct.Hit_0, align 4
  %7 = call i32 @dx.op.primitiveIndex.i32(i32 161)  ; PrimitiveIndex()
  %8 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %2, i32 %7, i32 0, i8 7, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %9 = extractvalue %dx.types.ResRet.f32 %8, 0
  %10 = extractvalue %dx.types.ResRet.f32 %8, 1
  %11 = extractvalue %dx.types.ResRet.f32 %8, 2
  %12 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %2, i32 %7, i32 12, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %13 = extractvalue %dx.types.ResRet.f32 %12, 0
  %14 = call float @dx.op.objectRayOrigin.f32(i32 149, i8 0)  ; ObjectRayOrigin(col)
  %15 = call float @dx.op.objectRayOrigin.f32(i32 149, i8 1)  ; ObjectRayOrigin(col)
  %16 = call float @dx.op.objectRayOrigin.f32(i32 149, i8 2)  ; ObjectRayOrigin(col)
  %17 = fsub fast float %14, %9
  %18 = fsub fast float %15, %10
  %19 = fsub fast float %16, %11
  %20 = call float @dx.op.objectRayDirection.f32(i32 150, i8 0)  ; ObjectRayDirection(col)
  %21 = call float @dx.op.objectRayDirection.f32(i32 150, i8 1)  ; ObjectRayDirection(col)
  %22 = call float @dx.op.objectRayDirection.f32(i32 150, i8 2)  ; ObjectRayDirection(col)
  %23 = call float @dx.op.dot3.f32(i32 55, float %17, float %18, float %19, float %20, float %21, float %22)  ; Dot3(ax,ay,az,bx,by,bz)
  %24 = fmul fast float %23, %23
  %25 = call float @dx.op.dot3.f32(i32 55, float %17, float %18, float %19, float %17, float %18, float %19)  ; Dot3(ax,ay,az,bx,by,bz)
  %26 = fsub fast float %24, %25
  %27 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %4, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %28 = extractvalue %dx.types.CBufRet.f32 %27, 3
  %29 = fmul fast float %13, %28
  %30 = fadd fast float %26, %29
  %31 = fcmp olt float %30, 0.000000e+00
  br i1 %31, label %32, label %33

; <label>:32                                      ; preds = %0
  br label %63

; <label>:33                                      ; preds = %0
  %34 = fsub fast float -0.000000e+00, %23
  %35 = call float @dx.op.unary.f32(i32 24, float %30)  ; Sqrt(value)
  %36 = fsub fast float %34, %35
  %37 = fmul fast float %36, %20
  %38 = fmul fast float %36, %21
  %39 = fmul fast float %36, %22
  %40 = fadd fast float %17, %37
  %41 = fadd fast float %18, %38
  %42 = fadd fast float %19, %39
  %43 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 0, i32 0
  store float %40, float* %43, align 4
  %44 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 0, i32 1
  store float %41, float* %44, align 4
  %45 = getelementptr %struct.Hit_0, %struct.Hit_0* %5, i32 0, i32 0, i32 2
  store float %42, float* %45, align 4
  %46 = call i1 @dx.op.reportHit.struct.Hit_0(i32 158, float %36, i32 1, %struct.Hit_0* %5)  ; ReportHit(THit,HitKind,Attributes)
  %47 = xor i1 %46, true
  br i1 %47, label %48, label %62

; <label>:48                                      ; preds = %33
  %49 = fmul fast float 2.000000e+00, %35
  %50 = fadd fast float %36, %49
  %51 = fsub fast float -0.000000e+00, %17
  %52 = fsub fast float -0.000000e+00, %18
  %53 = fsub fast float -0.000000e+00, %19
  %54 = call float @dx.op.rayTCurrent.f32(i32 154)  ; RayTCurrent()
  %55 = fmul fast float %51, %54
  %56 = fmul fast float %52, %54
  %57 = fmul fast float %53, %54
  %58 = getelementptr %struct.Hit_0, %struct.Hit_0* %6, i32 0, i32 0, i32 0
  store float %55, float* %58, align 4
  %59 = getelementptr %struct.Hit_0, %struct.Hit_0* %6, i32 0, i32 0, i32 1
  store float %56, float* %59, align 4
  %60 = getelementptr %struct.Hit_0, %struct.Hit_0* %6, i32 0, i32 0, i32 2
  store float %57, float* %60, align 4
  %61 = call i1 @dx.op.reportHit.struct.Hit_0(i32 158, float %50, i32 2, %struct.Hit_0* %6)  ; ReportHit(THit,HitKind,Attributes)
  br label %62

; <label>:62                                      ; preds = %48, %33
  br label %63

; <label>:63                                      ; preds = %62, %32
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
!dx.entryPoints = !{!10, !12}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{!5, null, !8, null}
!5 = !{!6}
!6 = !{i32 0, %"class.StructuredBuffer<Sphere>"* @spheres, !"spheres", i32 0, i32 1, i32 1, i32 12, i32 0, !7}
!7 = !{i32 1, i32 16}
!8 = !{!9}
!9 = !{i32 0, %record* @record, !"record", i32 0, i32 0, i32 1, i32 16, null}
!10 = !{null, !"", null, !4, !11}
!11 = !{i32 0, i64 16}
!12 = !{void ()* @intersect, !"intersect", null, null, !13}
!13 = !{i32 8, i32 8}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%record = type { [4 x i32] }
%struct.Light_0 = type { <3 x float>, <3 x float> }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.f32 = type { float, float, float, float }

@record = external constant %record, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.record(i32, %record) #0

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #1

define void @lamp(%struct.Light_0* %0) {
  %2 = load %record, %record* @record, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.record(i32 160, %record %2)  ; CreateHandleForLib(Resource)
  %4 = call %dx.types.CBufRet.f32 @dx.op.cbufferLoadLegacy.f32(i32 59, %dx.types.Handle %3, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %5 = extractvalue %dx.types.CBufRet.f32 %4, 0
  %6 = extractvalue %dx.types.CBufRet.f32 %4, 1
  %7 = extractvalue %dx.types.CBufRet.f32 %4, 2
  %8 = getelementptr %struct.Light_0, %struct.Light_0* %0, i32 0, i32 0, i32 0
  %9 = load float, float* %8, align 4
  %10 = getelementptr %struct.Light_0, %struct.Light_0* %0, i32 0, i32 0, i32 1
  %11 = load float, float* %10, align 4
  %12 = getelementptr %struct.Light_0, %struct.Light_0* %0, i32 0, i32 0, i32 2
  %13 = load float, float* %12, align 4
  %14 = load float, float* %8, align 4
  %15 = load float, float* %10, align 4
  %16 = load float, float* %12, align 4
  %17 = call float @dx.op.dot3.f32(i32 55, float %9, float %11, float %13, float %14, float %15, float %16)  ; Dot3(ax,ay,az,bx,by,bz)
  %18 = fdiv fast float %5, %17
  %19 = fdiv fast float %6, %17
  %20 = fdiv fast float %7, %17
  %21 = getelementptr %struct.Light_0, %struct.Light_0* %0, i32 0, i32 1, i32 0
  store float %18, float* %21, align 4
  %22 = getelementptr %struct.Light_0, %struct.Light_0* %0, i32 0, i32 1, i32 1
  store float %19, float* %22, align 4
  %23 = getelementptr %struct.Light_0, %struct.Light_0* %0, i32 0, i32 1, i32 2
  store float %20, float* %23, align 4
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind readnone }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!7, !8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %record* @record, !"record", i32 0, i32 0, i32 1, i32 16, null}
!7 = !{null, !"", null, !4, null}
!8 = !{void (%struct.Light_0*)* @lamp, !"lamp", null, null, !9}
!9 = !{i32 8, i32 12, i32 6, i32 24}
