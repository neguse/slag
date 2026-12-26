target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.Texture2D<vector<float, 4> >" = type { <4 x float> }
%"class.Texture2D<float>" = type { float }
%"class.Texture2DMS<vector<float, 2> >" = type { <2 x float> }
%"class.TextureCube<vector<float, 4> >" = type { <4 x float> }
%struct.SamplerState = type { i32 }
%struct.SamplerComparisonState = type { i32 }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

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

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sampleCmpBias.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float, float, float) #1

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.sampleCmpGrad.f32(i32, %dx.types.Handle, %dx.types.Handle, float, float, float, float, i32, i32, i32, float, float, float, float, float, float, float, float) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

define void @shade() {
  %1 = alloca [9 x i32], align 4
  %2 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 0 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 2, i32 1033 })  ; AnnotateHandle(res,props)
  %4 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 3 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %5 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %4, %dx.types.ResourceProperties { i32 14, i32 0 })  ; AnnotateHandle(res,props)
  %6 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 1, i32 1, i32 0, i8 0 }, i32 1, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %7 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %6, %dx.types.ResourceProperties { i32 2, i32 265 })  ; AnnotateHandle(res,props)
  %8 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 1, i32 1, i32 0, i8 3 }, i32 1, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %9 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %8, %dx.types.ResourceProperties { i32 32782, i32 0 })  ; AnnotateHandle(res,props)
  %10 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 2, i32 2, i32 0, i8 0 }, i32 2, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %11 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %10, %dx.types.ResourceProperties { i32 3, i32 521 })  ; AnnotateHandle(res,props)
  %12 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 3, i32 3, i32 0, i8 0 }, i32 3, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %13 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %12, %dx.types.ResourceProperties { i32 5, i32 1033 })  ; AnnotateHandle(res,props)
  %14 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %15 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %16 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %17 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %18 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %19 = call %dx.types.ResRet.f32 @dx.op.sample.f32(i32 60, %dx.types.Handle %3, %dx.types.Handle %5, float %14, float %15, float undef, float undef, i32 1, i32 0, i32 undef, float 5.000000e-01)  ; Sample(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,clamp)
  %20 = extractvalue %dx.types.ResRet.f32 %19, 0
  %21 = extractvalue %dx.types.ResRet.f32 %19, 1
  %22 = extractvalue %dx.types.ResRet.f32 %19, 2
  %23 = extractvalue %dx.types.ResRet.f32 %19, 3
  %24 = extractvalue %dx.types.ResRet.f32 %19, 4
  %25 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %24)  ; CheckAccessFullyMapped(status)
  %26 = and i1 true, %25
  %27 = zext i1 %26 to i32
  %28 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 0
  store i32 %27, i32* %28, align 4
  %29 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %3, %dx.types.Handle %5, float %14, float %15, float undef, float undef, i32 0, i32 0, i32 undef, float 2.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %30 = extractvalue %dx.types.ResRet.f32 %29, 0
  %31 = extractvalue %dx.types.ResRet.f32 %29, 1
  %32 = extractvalue %dx.types.ResRet.f32 %29, 2
  %33 = extractvalue %dx.types.ResRet.f32 %29, 3
  %34 = extractvalue %dx.types.ResRet.f32 %29, 4
  %35 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %34)  ; CheckAccessFullyMapped(status)
  %36 = and i1 true, %35
  %37 = zext i1 %36 to i32
  %38 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 1
  store i32 %37, i32* %38, align 4
  %39 = fadd fast float %20, %30
  %40 = fadd fast float %21, %31
  %41 = fadd fast float %22, %32
  %42 = fadd fast float %23, %33
  %43 = call %dx.types.ResRet.f32 @dx.op.sampleCmpLevelZero.f32(i32 65, %dx.types.Handle %7, %dx.types.Handle %9, float %14, float %15, float undef, float undef, i32 0, i32 0, i32 undef, float 5.000000e-01)  ; SampleCmpLevelZero(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue)
  %44 = extractvalue %dx.types.ResRet.f32 %43, 0
  %45 = extractvalue %dx.types.ResRet.f32 %43, 4
  %46 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %45)  ; CheckAccessFullyMapped(status)
  %47 = and i1 true, %46
  %48 = zext i1 %47 to i32
  %49 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 2
  store i32 %48, i32* %49, align 4
  %50 = fadd fast float %39, %44
  %51 = fadd fast float %40, %44
  %52 = fadd fast float %41, %44
  %53 = fadd fast float %42, %44
  %54 = fptosi float %16 to i32
  %55 = fptosi float %17 to i32
  %56 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %3, i32 0, i32 %54, i32 %55, i32 undef, i32 1, i32 1, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %57 = extractvalue %dx.types.ResRet.f32 %56, 0
  %58 = extractvalue %dx.types.ResRet.f32 %56, 1
  %59 = extractvalue %dx.types.ResRet.f32 %56, 2
  %60 = extractvalue %dx.types.ResRet.f32 %56, 3
  %61 = extractvalue %dx.types.ResRet.f32 %56, 4
  %62 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %61)  ; CheckAccessFullyMapped(status)
  %63 = and i1 true, %62
  %64 = zext i1 %63 to i32
  %65 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 3
  store i32 %64, i32* %65, align 4
  %66 = fadd fast float %50, %57
  %67 = fadd fast float %51, %58
  %68 = fadd fast float %52, %59
  %69 = fadd fast float %53, %60
  %70 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %11, i32 1, i32 %54, i32 %55, i32 undef, i32 1, i32 1, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %71 = extractvalue %dx.types.ResRet.f32 %70, 0
  %72 = extractvalue %dx.types.ResRet.f32 %70, 1
  %73 = extractvalue %dx.types.ResRet.f32 %70, 4
  %74 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %73)  ; CheckAccessFullyMapped(status)
  %75 = and i1 true, %74
  %76 = zext i1 %75 to i32
  %77 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 4
  store i32 %76, i32* %77, align 4
  %78 = fadd fast float %66, %71
  %79 = fadd fast float %67, %72
  %80 = call %dx.types.ResRet.f32 @dx.op.sampleCmpBias.f32(i32 255, %dx.types.Handle %7, %dx.types.Handle %9, float %14, float %15, float undef, float undef, i32 1, i32 1, i32 undef, float 5.000000e-01, float 2.500000e-01, float undef)  ; SampleCmpBias(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue,bias,clamp)
  %81 = extractvalue %dx.types.ResRet.f32 %80, 0
  %82 = extractvalue %dx.types.ResRet.f32 %80, 4
  %83 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %82)  ; CheckAccessFullyMapped(status)
  %84 = and i1 true, %83
  %85 = zext i1 %84 to i32
  %86 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 5
  store i32 %85, i32* %86, align 4
  %87 = fadd fast float %78, %81
  %88 = fadd fast float %79, %81
  %89 = fadd fast float %68, %81
  %90 = fadd fast float %69, %81
  %91 = call float @dx.op.unary.f32(i32 83, float %14)  ; DerivCoarseX(value)
  %92 = call float @dx.op.unary.f32(i32 83, float %15)  ; DerivCoarseX(value)
  %93 = call float @dx.op.unary.f32(i32 84, float %14)  ; DerivCoarseY(value)
  %94 = call float @dx.op.unary.f32(i32 84, float %15)  ; DerivCoarseY(value)
  %95 = call %dx.types.ResRet.f32 @dx.op.sampleCmpGrad.f32(i32 254, %dx.types.Handle %7, %dx.types.Handle %9, float %14, float %15, float undef, float undef, i32 1, i32 1, i32 undef, float 5.000000e-01, float %91, float %92, float undef, float %93, float %94, float undef, float undef)  ; SampleCmpGrad(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,compareValue,ddx0,ddx1,ddx2,ddy0,ddy1,ddy2,clamp)
  %96 = extractvalue %dx.types.ResRet.f32 %95, 0
  %97 = extractvalue %dx.types.ResRet.f32 %95, 4
  %98 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %97)  ; CheckAccessFullyMapped(status)
  %99 = and i1 true, %98
  %100 = zext i1 %99 to i32
  %101 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 6
  store i32 %100, i32* %101, align 4
  %102 = fadd fast float %87, %96
  %103 = fadd fast float %88, %96
  %104 = fadd fast float %89, %96
  %105 = fadd fast float %90, %96
  %106 = call %dx.types.ResRet.f32 @dx.op.sample.f32(i32 60, %dx.types.Handle %13, %dx.types.Handle %5, float %16, float %17, float %18, float undef, i32 undef, i32 undef, i32 undef, float 5.000000e-01)  ; Sample(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,clamp)
  %107 = extractvalue %dx.types.ResRet.f32 %106, 0
  %108 = extractvalue %dx.types.ResRet.f32 %106, 1
  %109 = extractvalue %dx.types.ResRet.f32 %106, 2
  %110 = extractvalue %dx.types.ResRet.f32 %106, 3
  %111 = extractvalue %dx.types.ResRet.f32 %106, 4
  %112 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %111)  ; CheckAccessFullyMapped(status)
  %113 = and i1 true, %112
  %114 = zext i1 %113 to i32
  %115 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 7
  store i32 %114, i32* %115, align 4
  %116 = fadd fast float %102, %107
  %117 = fadd fast float %103, %108
  %118 = fadd fast float %104, %109
  %119 = fadd fast float %105, %110
  %120 = call %dx.types.ResRet.f32 @dx.op.sampleLevel.f32(i32 62, %dx.types.Handle %13, %dx.types.Handle %5, float %16, float %17, float %18, float undef, i32 undef, i32 undef, i32 undef, float 2.000000e+00)  ; SampleLevel(srv,sampler,coord0,coord1,coord2,coord3,offset0,offset1,offset2,LOD)
  %121 = extractvalue %dx.types.ResRet.f32 %120, 0
  %122 = extractvalue %dx.types.ResRet.f32 %120, 1
  %123 = extractvalue %dx.types.ResRet.f32 %120, 2
  %124 = extractvalue %dx.types.ResRet.f32 %120, 3
  %125 = extractvalue %dx.types.ResRet.f32 %120, 4
  %126 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %125)  ; CheckAccessFullyMapped(status)
  %127 = and i1 true, %126
  %128 = zext i1 %127 to i32
  %129 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 8
  store i32 %128, i32* %129, align 4
  %130 = fadd fast float %116, %121
  %131 = fadd fast float %117, %122
  %132 = fadd fast float %118, %123
  %133 = fadd fast float %119, %124
  br label %134

; <label>:134                                     ; preds = %148, %0
  %135 = phi i1 [ true, %0 ], [ %149, %148 ]
  %136 = phi i32 [ 0, %0 ], [ %150, %148 ]
  %137 = icmp slt i32 %136, 9
  br i1 %137, label %143, label %138

; <label>:138                                     ; preds = %134
  %139 = select i1 %135, float %130, float 0.000000e+00
  %140 = select i1 %135, float %131, float 0.000000e+00
  %141 = select i1 %135, float %132, float 0.000000e+00
  %142 = select i1 %135, float %133, float 0.000000e+00
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %139)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %140)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %141)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %142)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void

; <label>:143                                     ; preds = %134
  br i1 %135, label %144, label %148

; <label>:144                                     ; preds = %143
  %145 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 %136
  %146 = load i32, i32* %145, align 4
  %147 = icmp ne i32 %146, 0
  br label %148

; <label>:148                                     ; preds = %144, %143
  %149 = phi i1 [ false, %143 ], [ %147, %144 ]
  %150 = add i32 %136, 1
  br label %134
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.viewIdState = !{!13}
!dx.entryPoints = !{!14}

!0 = !{!"slag"}
!1 = !{i32 1, i32 8}
!2 = !{!"ps", i32 6, i32 8}
!3 = !{!4, null, null, !10}
!4 = !{!5, !7, !8, !9}
!5 = !{i32 0, %"class.Texture2D<vector<float, 4> >"* undef, !"colors", i32 0, i32 0, i32 1, i32 2, i32 0, !6}
!6 = !{i32 0, i32 9}
!7 = !{i32 1, %"class.Texture2D<float>"* undef, !"depths", i32 0, i32 1, i32 1, i32 2, i32 0, !6}
!8 = !{i32 2, %"class.Texture2DMS<vector<float, 2> >"* undef, !"samples", i32 0, i32 2, i32 1, i32 3, i32 0, !6}
!9 = !{i32 3, %"class.TextureCube<vector<float, 4> >"* undef, !"around", i32 0, i32 3, i32 1, i32 5, i32 0, !6}
!10 = !{!11, !12}
!11 = !{i32 0, %struct.SamplerState* undef, !"s", i32 0, i32 0, i32 1, i32 0, null}
!12 = !{i32 1, %struct.SamplerComparisonState* undef, !"c", i32 0, i32 1, i32 1, i32 1, null}
!13 = !{[10 x i32] [i32 8, i32 4, i32 15, i32 15, i32 0, i32 0, i32 15, i32 15, i32 15, i32 0]}
!14 = !{void ()* @shade, !"shade", !15, !3, !25}
!15 = !{!16, !22, null}
!16 = !{!17, !20}
!17 = !{i32 0, !"UV", i8 9, i8 0, !18, i8 2, i32 1, i8 2, i32 0, i8 0, !19}
!18 = !{i32 0}
!19 = !{i32 3, i32 3}
!20 = !{i32 1, !"SV_Position", i8 9, i8 3, !18, i8 4, i32 1, i8 4, i32 1, i8 0, !21}
!21 = !{i32 3, i32 7}
!22 = !{!23}
!23 = !{i32 0, !"SV_Target", i8 9, i8 16, !18, i8 0, i32 1, i8 4, i32 0, i8 0, !24}
!24 = !{i32 3, i32 15}
!25 = !{i32 0, i64 4096}
