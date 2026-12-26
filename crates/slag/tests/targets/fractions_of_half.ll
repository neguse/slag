target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.Texture2D<vector<float, 4> >" = type { <4 x float> }
%"class.Texture2D<vector<float, 2> >" = type { <2 x float> }
%struct.SamplerState = type { i32 }
%"class.RWTexture2D<vector<float, 4> >" = type { <4 x float> }
%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #1

; Function Attrs: nounwind readonly
declare i1 @dx.op.checkAccessFullyMapped.i32(i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.textureGather.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.textureStore.f32(i32, %dx.types.Handle, i32, i32, i32, float, float, float, float, i8) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #2

define void @main() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %6 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %7 = call i32 @dx.op.threadId.i32(i32 93, i32 2)  ; ThreadId(component)
  %8 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %1, i32 %7, i32 %5, i32 %6, i32 undef, i32 1, i32 0, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %9 = extractvalue %dx.types.ResRet.f32 %8, 0
  %10 = extractvalue %dx.types.ResRet.f32 %8, 1
  %11 = extractvalue %dx.types.ResRet.f32 %8, 2
  %12 = extractvalue %dx.types.ResRet.f32 %8, 3
  %13 = extractvalue %dx.types.ResRet.f32 %8, 4
  %14 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %13)  ; CheckAccessFullyMapped(status)
  %15 = and i1 true, %14
  %16 = zext i1 %15 to i32
  %17 = fptrunc float %9 to half
  %18 = fptrunc float %10 to half
  %19 = fptrunc float %11 to half
  %20 = fptrunc float %12 to half
  %21 = and i32 %5, 1
  %22 = uitofp i32 %5 to float
  %23 = uitofp i32 %6 to float
  %24 = fdiv fast float %22, 2.560000e+02
  %25 = fdiv fast float %23, 2.560000e+02
  %26 = add i32 %21, 1
  %27 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 1, i32 %26, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %28 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %27, %dx.types.Handle %2, float %24, float %25, float undef, float undef, i32 0, i32 0, i32 undef, float 0.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %29 = extractvalue %dx.types.ResRet.f32 %28, 0
  %30 = extractvalue %dx.types.ResRet.f32 %28, 1
  %31 = fptrunc float %29 to half
  %32 = fptrunc float %30 to half
  %33 = call %dx.types.ResRet.f32 @dx.op.textureGather.f32(i32 73, %dx.types.Handle %1, %dx.types.Handle %2, float %24, float %25, float undef, float undef, i32 0, i32 0, i32 0)  ; TextureGather(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,channel)
  %34 = extractvalue %dx.types.ResRet.f32 %33, 0
  %35 = extractvalue %dx.types.ResRet.f32 %33, 1
  %36 = extractvalue %dx.types.ResRet.f32 %33, 2
  %37 = extractvalue %dx.types.ResRet.f32 %33, 3
  %38 = fptrunc float %34 to half
  %39 = fptrunc float %35 to half
  %40 = fptrunc float %36 to half
  %41 = fptrunc float %37 to half
  %42 = fmul fast half %17, %31
  %43 = fmul fast half %18, %31
  %44 = fmul fast half %19, %31
  %45 = fmul fast half %20, %31
  %46 = fmul fast half %38, %32
  %47 = fmul fast half %39, %32
  %48 = fmul fast half %40, %32
  %49 = fmul fast half %41, %32
  %50 = fadd fast half %42, %46
  %51 = fadd fast half %43, %47
  %52 = fadd fast half %44, %48
  %53 = fadd fast half %45, %49
  %54 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %3, i32 undef, i32 %5, i32 %6, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %55 = extractvalue %dx.types.ResRet.f32 %54, 0
  %56 = extractvalue %dx.types.ResRet.f32 %54, 1
  %57 = extractvalue %dx.types.ResRet.f32 %54, 2
  %58 = extractvalue %dx.types.ResRet.f32 %54, 3
  %59 = fptrunc float %55 to half
  %60 = fptrunc float %56 to half
  %61 = fptrunc float %57 to half
  %62 = fptrunc float %58 to half
  %63 = fadd fast half %50, %59
  %64 = fadd fast half %51, %60
  %65 = fadd fast half %52, %61
  %66 = fadd fast half %53, %62
  %67 = fpext half %63 to float
  %68 = fpext half %64 to float
  %69 = fpext half %65 to float
  %70 = fpext half %66 to float
  call void @dx.op.textureStore.f32(i32 67, %dx.types.Handle %3, i32 %5, i32 %6, i32 undef, float %67, float %68, float %69, float %70, i8 15)  ; TextureStore(srv,coord0,coord1,coord2,value0,value1,value2,value3,mask)
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %4, i32 %5, i32 0, i32 %16, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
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
!dx.entryPoints = !{!16}

!0 = !{!"slag"}
!1 = !{i32 1, i32 2}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 2}
!4 = !{!5, !10, null, !14}
!5 = !{!6, !8}
!6 = !{i32 0, %"class.Texture2D<vector<float, 4> >"* undef, !"colour", i32 0, i32 0, i32 1, i32 2, i32 0, !7}
!7 = !{i32 0, i32 14}
!8 = !{i32 1, [2 x %"class.Texture2D<vector<float, 2> >"]* undef, !"slope", i32 0, i32 1, i32 2, i32 2, i32 0, !9}
!9 = !{i32 0, i32 13}
!10 = !{!11, !12}
!11 = !{i32 0, %"class.RWTexture2D<vector<float, 4> >"* undef, !"result", i32 0, i32 0, i32 1, i32 2, i1 false, i1 false, i1 false, !7}
!12 = !{i32 1, %"class.RWStructuredBuffer<unsigned int>"* undef, !"codes", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !13}
!13 = !{i32 1, i32 4}
!14 = !{!15}
!15 = !{i32 0, %struct.SamplerState* undef, !"smooth", i32 0, i32 0, i32 1, i32 0, null}
!16 = !{void ()* @main, !"main", null, !4, !17}
!17 = !{i32 0, i64 8400944, i32 4, !18}
!18 = !{i32 8, i32 8, i32 1}
