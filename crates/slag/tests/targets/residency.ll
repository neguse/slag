target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.Texture2D<vector<float, 4> >" = type { <4 x float> }
%"class.Texture2D<float>" = type { float }
%"class.Texture2DMS<vector<float, 2> >" = type { <2 x float> }
%struct.SamplerState = type { i32 }
%struct.SamplerComparisonState = type { i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sample.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float) #1

; Function Attrs: nounwind readonly
declare i1 @dx.op.checkAccessFullyMapped.i32(i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sampleCmpLevelZero.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

define void @shade() {
  %1 = alloca [5 x i32], align 4
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 3, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %6 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 2, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %7 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call %dx.types.ResRet.f32 @dx.op.sample.f32(i32 60, %dx.types.Handle %2, %dx.types.Handle %3, float %7, float %8, float undef, float undef, i32 1, i32 0, i32 undef, float 5.000000e-01)  ; Sample(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,clamp)
  %12 = extractvalue %dx.types.ResRet.f32 %11, 0
  %13 = extractvalue %dx.types.ResRet.f32 %11, 1
  %14 = extractvalue %dx.types.ResRet.f32 %11, 2
  %15 = extractvalue %dx.types.ResRet.f32 %11, 3
  %16 = extractvalue %dx.types.ResRet.f32 %11, 4
  %17 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %16)  ; CheckAccessFullyMapped(status)
  %18 = and i1 true, %17
  %19 = zext i1 %18 to i32
  %20 = getelementptr [5 x i32], [5 x i32]* %1, i32 0, i32 0
  store i32 %19, i32* %20, align 4
  %21 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %2, %dx.types.Handle %3, float %7, float %8, float undef, float undef, i32 0, i32 0, i32 undef, float 2.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %22 = extractvalue %dx.types.ResRet.f32 %21, 0
  %23 = extractvalue %dx.types.ResRet.f32 %21, 1
  %24 = extractvalue %dx.types.ResRet.f32 %21, 2
  %25 = extractvalue %dx.types.ResRet.f32 %21, 3
  %26 = extractvalue %dx.types.ResRet.f32 %21, 4
  %27 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %26)  ; CheckAccessFullyMapped(status)
  %28 = and i1 true, %27
  %29 = zext i1 %28 to i32
  %30 = getelementptr [5 x i32], [5 x i32]* %1, i32 0, i32 1
  store i32 %29, i32* %30, align 4
  %31 = fadd fast float %12, %22
  %32 = fadd fast float %13, %23
  %33 = fadd fast float %14, %24
  %34 = fadd fast float %15, %25
  %35 = call %dx.types.ResRet.f32 @dx.op.sampleCmpLevelZero.f32(i32 65, %dx.types.Handle %4, %dx.types.Handle %5, float %7, float %8, float undef, float undef, i32 0, i32 0, i32 undef, float 5.000000e-01)  ; SampleCmpLevelZero(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue)
  %36 = extractvalue %dx.types.ResRet.f32 %35, 0
  %37 = extractvalue %dx.types.ResRet.f32 %35, 4
  %38 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %37)  ; CheckAccessFullyMapped(status)
  %39 = and i1 true, %38
  %40 = zext i1 %39 to i32
  %41 = getelementptr [5 x i32], [5 x i32]* %1, i32 0, i32 2
  store i32 %40, i32* %41, align 4
  %42 = fadd fast float %31, %36
  %43 = fadd fast float %32, %36
  %44 = fadd fast float %33, %36
  %45 = fadd fast float %34, %36
  %46 = fptosi float %9 to i32
  %47 = fptosi float %10 to i32
  %48 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %2, i32 0, i32 %46, i32 %47, i32 undef, i32 1, i32 1, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %49 = extractvalue %dx.types.ResRet.f32 %48, 0
  %50 = extractvalue %dx.types.ResRet.f32 %48, 1
  %51 = extractvalue %dx.types.ResRet.f32 %48, 2
  %52 = extractvalue %dx.types.ResRet.f32 %48, 3
  %53 = extractvalue %dx.types.ResRet.f32 %48, 4
  %54 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %53)  ; CheckAccessFullyMapped(status)
  %55 = and i1 true, %54
  %56 = zext i1 %55 to i32
  %57 = getelementptr [5 x i32], [5 x i32]* %1, i32 0, i32 3
  store i32 %56, i32* %57, align 4
  %58 = fadd fast float %42, %49
  %59 = fadd fast float %43, %50
  %60 = fadd fast float %44, %51
  %61 = fadd fast float %45, %52
  %62 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %6, i32 1, i32 %46, i32 %47, i32 undef, i32 1, i32 1, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %63 = extractvalue %dx.types.ResRet.f32 %62, 0
  %64 = extractvalue %dx.types.ResRet.f32 %62, 1
  %65 = extractvalue %dx.types.ResRet.f32 %62, 4
  %66 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %65)  ; CheckAccessFullyMapped(status)
  %67 = and i1 true, %66
  %68 = zext i1 %67 to i32
  %69 = getelementptr [5 x i32], [5 x i32]* %1, i32 0, i32 4
  store i32 %68, i32* %69, align 4
  %70 = fadd fast float %58, %63
  %71 = fadd fast float %59, %64
  br label %72

; <label>:72                                      ; preds = %86, %0
  %73 = phi i1 [ true, %0 ], [ %87, %86 ]
  %74 = phi i32 [ 0, %0 ], [ %88, %86 ]
  %75 = icmp slt i32 %74, 5
  br i1 %75, label %81, label %76

; <label>:76                                      ; preds = %72
  %77 = select i1 %73, float %70, float 0.000000e+00
  %78 = select i1 %73, float %71, float 0.000000e+00
  %79 = select i1 %73, float %60, float 0.000000e+00
  %80 = select i1 %73, float %61, float 0.000000e+00
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %77)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %78)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %79)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %80)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void

; <label>:81                                      ; preds = %72
  br i1 %73, label %82, label %86

; <label>:82                                      ; preds = %81
  %83 = getelementptr [5 x i32], [5 x i32]* %1, i32 0, i32 %74
  %84 = load i32, i32* %83, align 4
  %85 = icmp ne i32 %84, 0
  br label %86

; <label>:86                                      ; preds = %82, %81
  %87 = phi i1 [ false, %81 ], [ %85, %82 ]
  %88 = add i32 %74, 1
  br label %72
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!13}
!dx.entryPoints = !{!14}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 0}
!4 = !{!5, null, null, !10}
!5 = !{!6, !8, !9}
!6 = !{i32 0, %"class.Texture2D<vector<float, 4> >"* undef, !"colors", i32 0, i32 0, i32 1, i32 2, i32 0, !7}
!7 = !{i32 0, i32 9}
!8 = !{i32 1, %"class.Texture2D<float>"* undef, !"depths", i32 0, i32 1, i32 1, i32 2, i32 0, !7}
!9 = !{i32 2, %"class.Texture2DMS<vector<float, 2> >"* undef, !"samples", i32 0, i32 2, i32 1, i32 3, i32 0, !7}
!10 = !{!11, !12}
!11 = !{i32 0, %struct.SamplerState* undef, !"s", i32 0, i32 0, i32 1, i32 0, null}
!12 = !{i32 1, %struct.SamplerComparisonState* undef, !"c", i32 0, i32 1, i32 1, i32 1, null}
!13 = !{[10 x i32] [i32 8, i32 4, i32 15, i32 15, i32 0, i32 0, i32 15, i32 15, i32 0, i32 0]}
!14 = !{void ()* @shade, !"shade", !15, !4, !24}
!15 = !{!16, !21, null}
!16 = !{!17, !20}
!17 = !{i32 0, !"UV", i8 9, i8 0, !18, i8 2, i32 1, i8 2, i32 0, i8 0, !19}
!18 = !{i32 0}
!19 = !{i32 3, i32 3}
!20 = !{i32 1, !"SV_Position", i8 9, i8 3, !18, i8 4, i32 1, i8 4, i32 1, i8 0, !19}
!21 = !{!22}
!22 = !{i32 0, !"SV_Target", i8 9, i8 16, !18, i8 0, i32 1, i8 4, i32 0, i8 0, !23}
!23 = !{i32 3, i32 15}
!24 = !{i32 0, i64 4096}
