target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%Start = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }
%struct.RaytracingAccelerationStructure = type { i32 }
%struct.Ray_0 = type { <3 x float>, i32, [6 x float] }
%"class.RWStructuredBuffer<unsigned int>" = type { i32 }

@counter = internal unnamed_addr global i32 3, align 4
@Start = external constant %dx.types.Handle, align 4
@table = internal unnamed_addr global [4 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 4.000000e+00], align 4
@pair = internal unnamed_addr global [2 x i32] zeroinitializer, align 4
@sent.0 = internal unnamed_addr global [3 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00], align 4
@sent.1 = internal unnamed_addr global i32 4, align 4
@sent.2 = internal unnamed_addr global [6 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 4.000000e+00, float 5.000000e+00, float 6.000000e+00], align 4
@scene = external constant %dx.types.Handle, align 4
@together = addrspace(3) global [4 x i32] undef, align 4
@seen = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #2

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.traceRay.struct.Ray_0(i32, %dx.types.Handle, i32, i32, i32, i32, i32, float, float, float, float, float, float, float, float, %struct.Ray_0*) #0

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #3

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind
define i32 @"\01?next@@YAHXZ"() #0 {
  %1 = load i32, i32* @counter, align 4
  %2 = add i32 %1, 2
  store i32 %2, i32* @counter, align 4
  %3 = load i32, i32* @counter, align 4
  ret i32 %3
}

; Function Attrs: nounwind
define i32 @"\01?again@@YAHXZ"() #0 {
  %1 = load %dx.types.Handle, %dx.types.Handle* @Start, align 4
  %2 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %1)  ; CreateHandleForLib(Resource)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %4 = load i32, i32* @counter, align 4
  %5 = add i32 %4, 2
  store i32 %5, i32* @counter, align 4
  %6 = load i32, i32* @counter, align 4
  %7 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %3, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %8 = extractvalue %dx.types.CBufRet.i32 %7, 0
  %9 = add i32 %6, %8
  ret i32 %9
}

; Function Attrs: nounwind
define float @"\01?slot@@YAMHM@Z"(i32 %0, float %1) #0 {
  %3 = getelementptr [4 x float], [4 x float]* @table, i32 0, i32 %0
  %4 = load float, float* %3, align 4
  store float %1, float* %3, align 4
  %5 = add i32 %0, 1
  %6 = getelementptr [4 x float], [4 x float]* @table, i32 0, i32 %5
  %7 = load float, float* %6, align 4
  %8 = fadd fast float %4, %7
  ret float %8
}

; Function Attrs: nounwind
define <2 x i32> @"\01?swap@@YA?AV?$vector@H$01@@H@Z"(i32 %0) #0 {
  %2 = getelementptr [2 x i32], [2 x i32]* @pair, i32 0, i32 0
  %3 = load i32, i32* %2, align 4
  %4 = getelementptr [2 x i32], [2 x i32]* @pair, i32 0, i32 1
  %5 = load i32, i32* %4, align 4
  %6 = load i32, i32* @counter, align 4
  store i32 %0, i32* %2, align 4
  store i32 %6, i32* %4, align 4
  %7 = insertelement <2 x i32> zeroinitializer, i32 %3, i32 0
  %8 = insertelement <2 x i32> %7, i32 %5, i32 1
  ret <2 x i32> %8
}

; Function Attrs: nounwind
define <2 x i32> @"\01?kept@@YA?AV?$vector@H$01@@XZ"() #0 {
  %1 = getelementptr [2 x i32], [2 x i32]* @pair, i32 0, i32 0
  %2 = load i32, i32* %1, align 4
  %3 = getelementptr [2 x i32], [2 x i32]* @pair, i32 0, i32 1
  %4 = load i32, i32* %3, align 4
  %5 = insertelement <2 x i32> zeroinitializer, i32 %2, i32 0
  %6 = insertelement <2 x i32> %5, i32 %4, i32 1
  ret <2 x i32> %6
}

; Function Attrs: nounwind
define <3 x float> @"\01?trace@@YA?AV?$vector@M$02@@V1@@Z"(<3 x float> %0) #0 {
  %2 = alloca %struct.Ray_0, align 4
  %3 = load %dx.types.Handle, %dx.types.Handle* @scene, align 4
  %4 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %3)  ; CreateHandleForLib(Resource)
  %5 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %4, %dx.types.ResourceProperties { i32 16, i32 0 })  ; AnnotateHandle(res,props)
  %6 = extractelement <3 x float> %0, i32 0
  %7 = extractelement <3 x float> %0, i32 1
  %8 = extractelement <3 x float> %0, i32 2
  %9 = load i32, i32* @sent.1, align 4
  %10 = add i32 %9, 1
  store i32 %10, i32* @sent.1, align 4
  %11 = getelementptr [3 x float], [3 x float]* @sent.0, i32 0, i32 0
  %12 = load float, float* %11, align 4
  %13 = getelementptr [3 x float], [3 x float]* @sent.0, i32 0, i32 1
  %14 = load float, float* %13, align 4
  %15 = getelementptr [3 x float], [3 x float]* @sent.0, i32 0, i32 2
  %16 = load float, float* %15, align 4
  %17 = load i32, i32* @sent.1, align 4
  %18 = getelementptr [6 x float], [6 x float]* @sent.2, i32 0, i32 0
  %19 = load float, float* %18, align 4
  %20 = getelementptr [6 x float], [6 x float]* @sent.2, i32 0, i32 1
  %21 = load float, float* %20, align 4
  %22 = getelementptr [6 x float], [6 x float]* @sent.2, i32 0, i32 2
  %23 = load float, float* %22, align 4
  %24 = getelementptr [6 x float], [6 x float]* @sent.2, i32 0, i32 3
  %25 = load float, float* %24, align 4
  %26 = getelementptr [6 x float], [6 x float]* @sent.2, i32 0, i32 4
  %27 = load float, float* %26, align 4
  %28 = getelementptr [6 x float], [6 x float]* @sent.2, i32 0, i32 5
  %29 = load float, float* %28, align 4
  %30 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 0, i32 0
  store float %12, float* %30, align 4
  %31 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 0, i32 1
  store float %14, float* %31, align 4
  %32 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 0, i32 2
  store float %16, float* %32, align 4
  %33 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 1
  store i32 %17, i32* %33, align 4
  %34 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 2, i32 0
  store float %19, float* %34, align 4
  %35 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 2, i32 1
  store float %21, float* %35, align 4
  %36 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 2, i32 2
  store float %23, float* %36, align 4
  %37 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 2, i32 3
  store float %25, float* %37, align 4
  %38 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 2, i32 4
  store float %27, float* %38, align 4
  %39 = getelementptr %struct.Ray_0, %struct.Ray_0* %2, i32 0, i32 2, i32 5
  store float %29, float* %39, align 4
  call void @dx.op.traceRay.struct.Ray_0(i32 157, %dx.types.Handle %5, i32 0, i32 255, i32 0, i32 1, i32 0, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float 0.000000e+00, float %6, float %7, float %8, float 1.000000e+02, %struct.Ray_0* %2)  ; TraceRay(AccelerationStructure,RayFlags,InstanceInclusionMask,RayContributionToHitGroupIndex,MultiplierForGeometryContributionToShaderIndex,MissShaderIndex,Origin_X,Origin_Y,Origin_Z,TMin,Direction_X,Direction_Y,Direction_Z,TMax,payload)
  %40 = load float, float* %30, align 4
  %41 = load float, float* %31, align 4
  %42 = load float, float* %32, align 4
  %43 = load i32, i32* %33, align 4
  %44 = load float, float* %34, align 4
  %45 = load float, float* %35, align 4
  %46 = load float, float* %36, align 4
  %47 = load float, float* %37, align 4
  %48 = load float, float* %38, align 4
  %49 = load float, float* %39, align 4
  store float %40, float* %11, align 4
  store float %41, float* %13, align 4
  store float %42, float* %15, align 4
  store i32 %43, i32* @sent.1, align 4
  store float %44, float* %18, align 4
  store float %45, float* %20, align 4
  store float %46, float* %22, align 4
  store float %47, float* %24, align 4
  store float %48, float* %26, align 4
  store float %49, float* %28, align 4
  %50 = load float, float* %11, align 4
  %51 = load float, float* %13, align 4
  %52 = load float, float* %15, align 4
  %53 = load float, float* %24, align 4
  %54 = fmul fast float %50, %53
  %55 = fmul fast float %51, %53
  %56 = fmul fast float %52, %53
  %57 = insertelement <3 x float> zeroinitializer, float %54, i32 0
  %58 = insertelement <3 x float> %57, float %55, i32 1
  %59 = insertelement <3 x float> %58, float %56, i32 2
  ret <3 x float> %59
}

; Function Attrs: nounwind
define i32 @"\01?depth@@YAHXZ"() #0 {
  %1 = load i32, i32* @sent.1, align 4
  ret i32 %1
}

; Function Attrs: nounwind
define void @"\01?share@@YAXH@Z"(i32 %0) #0 {
  %2 = load %dx.types.Handle, %dx.types.Handle* @seen, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %2)  ; CreateHandleForLib(Resource)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %5 = getelementptr [4 x i32], [4 x i32] addrspace(3)* @together, i32 0, i32 %0
  %6 = atomicrmw add i32 addrspace(3)* %5, i32 1 seq_cst
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  %7 = load i32, i32 addrspace(3)* %5, align 4
  %8 = add i32 %0, 1
  %9 = getelementptr [4 x i32], [4 x i32] addrspace(3)* @together, i32 0, i32 %8
  %10 = load i32, i32 addrspace(3)* %9, align 4
  %11 = sub i32 %7, %10
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %4, i32 %0, i32 0, i32 %11, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind readnone }
attributes #3 = { noduplicate nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!13}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{!5, !8, !11, null}
!5 = !{!6}
!6 = !{i32 0, %struct.RaytracingAccelerationStructure* bitcast (%dx.types.Handle* @scene to %struct.RaytracingAccelerationStructure*), !"scene", i32 0, i32 0, i32 1, i32 16, i32 0, !7}
!7 = !{i32 0, i32 4}
!8 = !{!9}
!9 = !{i32 0, %"class.RWStructuredBuffer<unsigned int>"* bitcast (%dx.types.Handle* @seen to %"class.RWStructuredBuffer<unsigned int>"*), !"seen", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 4}
!11 = !{!12}
!12 = !{i32 0, %Start* bitcast (%dx.types.Handle* @Start to %Start*), !"Start", i32 0, i32 0, i32 1, i32 8, null}
!13 = !{null, !"", null, !4, !14}
!14 = !{i32 0, i64 16}
