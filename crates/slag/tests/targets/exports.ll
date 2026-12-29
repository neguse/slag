target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Sample = type { <3 x float>, i32 }
%struct.Sample = type { [4 x i32] }
%"class.RWStructuredBuffer<Sample>" = type { %struct.Sample }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }
%"class.Texture2D<vector<float, 4> >" = type { <4 x float> }

@samples = external constant %dx.types.Handle, align 4
@image = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare float @dx.op.binary.f32(i32, float, float) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #3

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32, %dx.types.Handle, i32, i32, i8, i32) #3

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32, %dx.types.Handle, i32, i32, i8, i32) #3

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #4

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #4

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #3

; Function Attrs: nounwind
define float @"\01?shade@@YAMUSample@@AIAM@Z"(%struct.Sample* nocapture readonly %0, float* noalias nocapture dereferenceable(4) %1) #0 {
  %3 = alloca float, align 4
  %4 = getelementptr %struct.Sample, %struct.Sample* %0, i32 0, i32 0
  %5 = load <3 x float>, <3 x float>* %4, align 4
  %6 = extractelement <3 x float> %5, i32 1
  %7 = getelementptr %struct.Sample, %struct.Sample* %0, i32 0, i32 1
  %8 = load i32, i32* %7, align 4
  %9 = icmp ne i32 %8, 0
  %10 = load float, float* %1, align 4
  store float %10, float* %3, align 4
  %11 = call float @dx.op.binary.f32(i32 35, float %6, float 0x3FB99999A0000000)  ; FMax(a,b)
  %12 = load float, float* %3, align 4
  %13 = fadd fast float %12, %11
  store float %13, float* %3, align 4
  br i1 %9, label %14, label %16

; <label>:14                                      ; preds = %2
  %15 = load float, float* %3, align 4
  br label %16

; <label>:16                                      ; preds = %14, %2
  %17 = phi float [ 0.000000e+00, %2 ], [ %15, %14 ]
  %18 = load float, float* %3, align 4
  store float %18, float* %1, align 4
  ret float %17
}

; Function Attrs: nounwind
define void @"\01?keep@@YAXIUSample@@U1@@Z"(i32 %0, %struct.Sample* nocapture readonly %1, %struct.Sample* noalias nocapture %2) #2 {
  %4 = alloca [3 x float], align 4
  %5 = load %dx.types.Handle, %dx.types.Handle* @samples, align 4
  %6 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %5)  ; CreateHandleForLib(Resource)
  %7 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %6, %dx.types.ResourceProperties { i32 4620, i32 16 })  ; AnnotateHandle(res,props)
  %8 = getelementptr %struct.Sample, %struct.Sample* %1, i32 0, i32 0
  %9 = load <3 x float>, <3 x float>* %8, align 4
  %10 = extractelement <3 x float> %9, i32 0
  %11 = extractelement <3 x float> %9, i32 1
  %12 = extractelement <3 x float> %9, i32 2
  %13 = getelementptr %struct.Sample, %struct.Sample* %1, i32 0, i32 1
  %14 = load i32, i32* %13, align 4
  %15 = icmp ne i32 %14, 0
  %16 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %7, i32 %0, i32 0, i8 7, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %17 = extractvalue %dx.types.ResRet.f32 %16, 0
  %18 = extractvalue %dx.types.ResRet.f32 %16, 1
  %19 = extractvalue %dx.types.ResRet.f32 %16, 2
  %20 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %7, i32 %0, i32 12, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %21 = extractvalue %dx.types.ResRet.i32 %20, 0
  %22 = icmp ne i32 %21, 0
  %23 = getelementptr [3 x float], [3 x float]* %4, i32 0, i32 0
  store float %17, float* %23, align 4
  %24 = getelementptr [3 x float], [3 x float]* %4, i32 0, i32 1
  store float %18, float* %24, align 4
  %25 = getelementptr [3 x float], [3 x float]* %4, i32 0, i32 2
  store float %19, float* %25, align 4
  %26 = zext i1 %22 to i32
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %7, i32 %0, i32 0, float %10, float %11, float %12, float undef, i8 7, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %27 = zext i1 %15 to i32
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %7, i32 %0, i32 12, i32 %27, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %28 = getelementptr [3 x float], [3 x float]* %4, i32 0, i32 0
  %29 = load float, float* %28, align 4
  %30 = getelementptr [3 x float], [3 x float]* %4, i32 0, i32 1
  %31 = load float, float* %30, align 4
  %32 = getelementptr [3 x float], [3 x float]* %4, i32 0, i32 2
  %33 = load float, float* %32, align 4
  %34 = icmp ne i32 %26, 0
  %35 = getelementptr %struct.Sample, %struct.Sample* %2, i32 0, i32 0
  %36 = insertelement <3 x float> zeroinitializer, float %29, i32 0
  %37 = insertelement <3 x float> %36, float %31, i32 1
  %38 = insertelement <3 x float> %37, float %33, i32 2
  store <3 x float> %38, <3 x float>* %35, align 4
  %39 = getelementptr %struct.Sample, %struct.Sample* %2, i32 0, i32 1
  %40 = zext i1 %34 to i32
  store i32 %40, i32* %39, align 4
  ret void
}

; Function Attrs: nounwind
define <4 x float> @"\01?texel@@YA?AV?$vector@M$03@@V?$vector@I$01@@@Z"(<2 x i32> %0) #4 {
  %2 = load %dx.types.Handle, %dx.types.Handle* @image, align 4
  %3 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %2)  ; CreateHandleForLib(Resource)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 2, i32 1033 })  ; AnnotateHandle(res,props)
  %5 = extractelement <2 x i32> %0, i32 0
  %6 = extractelement <2 x i32> %0, i32 1
  %7 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %4, i32 0, i32 %5, i32 %6, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %8 = extractvalue %dx.types.ResRet.f32 %7, 0
  %9 = extractvalue %dx.types.ResRet.f32 %7, 1
  %10 = extractvalue %dx.types.ResRet.f32 %7, 2
  %11 = extractvalue %dx.types.ResRet.f32 %7, 3
  %12 = insertelement <4 x float> zeroinitializer, float %8, i32 0
  %13 = insertelement <4 x float> %12, float %9, i32 1
  %14 = insertelement <4 x float> %13, float %10, i32 2
  %15 = insertelement <4 x float> %14, float %11, i32 3
  ret <4 x float> %15
}

attributes #0 = { nounwind }
attributes #1 = { nounwind readnone }
attributes #2 = { nounwind }
attributes #3 = { nounwind readonly }
attributes #4 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{!5, !8, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.Texture2D<vector<float, 4> >"* bitcast (%dx.types.Handle* @image to %"class.Texture2D<vector<float, 4> >"*), !"image", i32 0, i32 0, i32 1, i32 2, i32 0, !7}
!7 = !{i32 0, i32 9}
!8 = !{!9}
!9 = !{i32 0, %"class.RWStructuredBuffer<Sample>"* bitcast (%dx.types.Handle* @samples to %"class.RWStructuredBuffer<Sample>"*), !"samples", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 16}
!11 = !{null, !"", null, !4, !12}
!12 = !{i32 0, i64 16}
